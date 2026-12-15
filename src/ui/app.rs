use crate::backend::NexusBackend;
use crate::events::AppEvent;
use crate::models::{
    AddManualGameInput, AppSettings, CoverCacheStats, CoverSyncProgressPayload, DiskInfo, Game,
    UpdateGameInput,
};
use crate::theme_engine::{
    build_dynamic_theme_css, read_windows_system_theme, resolve_effective_theme,
};
use crate::ui::add_game_modal::AddGameModal;
use crate::ui::favorites_view::FavoritesView;
use crate::ui::game_detail_drawer::GameDetailDrawer;
use crate::ui::home_view::HomeView;
use crate::ui::installed_view::InstalledView;
use crate::ui::library_view::LibraryView;
use crate::ui::settings_view::{SettingsSection, SettingsView};
use crate::ui::sidebar::{NavTab, Sidebar};
use crate::ui::topbar::TopBar;
use crate::ui::update_modal::UpdateModal;
use crate::updater::{UpdateCheckOutcome, UpdateInfo};
use dioxus::prelude::*;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, PartialEq)]
struct ToastState {
    message: String,
    is_error: bool,
    id: u64,
}

#[component]
pub fn NexusApp() -> Element {
    let backend = use_context::<NexusBackend>();

    // One-time mount bootstrap (NEVER re-executed on subsequent renders!)
    let boot_once = use_hook(|| {
        let (g, s, ls, dp) = backend
            .get_initial_state_fast()
            .unwrap_or_else(|_| (Vec::new(), AppSettings::default(), None, String::new()));
        let tab_env = NexusBackend::get_initial_tab();
        let (tab, sec) = match tab_env.as_deref() {
            Some("library") => (NavTab::Library, SettingsSection::General),
            Some("installed") => (NavTab::Installed, SettingsSection::General),
            Some("favorites") => (NavTab::Favorites, SettingsSection::General),
            Some("settings") => (NavTab::Settings, SettingsSection::General),
            Some("settings:interface") => (NavTab::Settings, SettingsSection::Interface),
            _ => (NavTab::Home, SettingsSection::General),
        };
        let os_theme = if s.interface.theme_mode == "auto" {
            read_windows_system_theme()
        } else {
            "dark"
        };
        let arc_games: Vec<Arc<Game>> = g.into_iter().map(Arc::new).collect();
        (tab, sec, arc_games, s, ls, dp, os_theme)
    });

    let mut active_tab = use_signal(|| boot_once.0);
    let settings_section = use_signal(|| boot_once.1);
    let mut games = use_signal(|| boot_once.2.clone());
    let mut disks = use_signal(Vec::<DiskInfo>::new);
    let mut settings = use_signal(|| boot_once.3.clone());
    let mut last_scan_at = use_signal(|| boot_once.4.clone());
    let data_path = use_signal(|| boot_once.5.clone());
    let mut system_theme = use_signal(|| boot_once.6);

    let mut search_input = use_signal(String::new);
    let mut debounced_search = use_signal(String::new);
    let mut search_debounce_seq = use_signal(|| 0u64);
    let mut webview_suspended = use_signal(|| false);
    let mut scanning = use_signal(|| false);
    let mut cover_sync = use_signal(|| Option::<CoverSyncProgressPayload>::None);
    let mut cache_stats = use_signal(|| Option::<CoverCacheStats>::None);
    let mut clearing_cache = use_signal(|| false);
    let mut fetching_single_cover = use_signal(|| false);
    let mut refreshing_disks = use_signal(|| false);
    let mut is_maximized = use_signal(|| dioxus_desktop::window().is_maximized());
    let mut add_modal_open = use_signal(|| false);
    let mut add_modal_error = use_signal(|| Option::<String>::None);
    let mut selected_game_id = use_signal(|| Option::<String>::None);
    let mut available_update = use_signal(|| Option::<UpdateInfo>::None);
    let mut checking_updates = use_signal(|| false);
    let mut toast = use_signal(|| Option::<ToastState>::None);
    let mut toast_seq = use_signal(|| 0u64);
    let mut settings_save_seq = use_signal(|| 0u64);

    let mut push_toast = move |message: String, is_error: bool| {
        let next_id = *toast_seq.read() + 1;
        toast_seq.set(next_id);
        toast.set(Some(ToastState {
            message,
            is_error,
            id: next_id,
        }));
        spawn(async move {
            tokio::time::sleep(Duration::from_secs(4)).await;
            if toast.read().as_ref().map(|t| t.id) == Some(next_id) {
                toast.set(None);
            }
        });
    };

    // 1. Event-driven backend listener: sleeps at 0% CPU until a worker thread emits a real event.
    {
        let backend_ev = backend.clone();
        use_future(move || {
            let backend_ev = backend_ev.clone();
            async move {
                loop {
                    let batch = backend_ev.events.wait_and_drain().await;
                    for ev in batch {
                        match ev {
                            AppEvent::PlaytimeTick(payload) => {
                                let update_map: HashMap<String, _> = payload
                                    .updates
                                    .into_iter()
                                    .map(|u| (u.id.clone(), u))
                                    .collect();
                                let active_set: HashSet<String> =
                                    payload.active_game_ids.into_iter().collect();

                                // Check whether any game state actually changed before mutating the signal
                                let needs_write = {
                                    let cur = games.read();
                                    cur.iter().any(|g| {
                                        let running_now = active_set.contains(&g.id);
                                        if let Some(upd) = update_map.get(&g.id) {
                                            g.playtime_seconds != upd.playtime_seconds
                                                || g.current_session_seconds
                                                    != upd.current_session_seconds
                                                || g.is_running != upd.is_running
                                                || (upd.last_played.is_some()
                                                    && g.last_played != upd.last_played)
                                        } else {
                                            g.is_running != running_now
                                        }
                                    })
                                };

                                if needs_write {
                                    let mut cur = games.write();
                                    for g_arc in cur.iter_mut() {
                                        let running_now = active_set.contains(&g_arc.id);
                                        if let Some(upd) = update_map.get(&g_arc.id) {
                                            let g = Arc::make_mut(g_arc);
                                            g.playtime_seconds = upd.playtime_seconds;
                                            g.current_session_seconds = upd.current_session_seconds;
                                            if upd.last_played.is_some() {
                                                g.last_played = upd.last_played.clone();
                                            }
                                            g.is_running = upd.is_running;
                                        } else if g_arc.is_running != running_now {
                                            let g = Arc::make_mut(g_arc);
                                            g.is_running = running_now;
                                            if !running_now {
                                                g.current_session_seconds = 0;
                                            }
                                        }
                                    }
                                }
                            }
                            AppEvent::CoverUpdated(payload) => {
                                let mut cur = games.write();
                                if let Some(g_arc) = cur.iter_mut().find(|x| x.id == payload.game_id) {
                                    let g = Arc::make_mut(g_arc);
                                    g.cover_path = payload.cover_path;
                                    if payload.hero_path.is_some() {
                                        g.hero_path = payload.hero_path;
                                    }
                                    if payload.header_path.is_some() {
                                        g.header_path = payload.header_path;
                                    }
                                    g.cover_width = payload.cover_width;
                                    g.cover_height = payload.cover_height;
                                    g.cover_source = payload.cover_source;
                                    g.manual_cover = payload.manual_cover;
                                }
                            }
                            AppEvent::CoverSyncProgress(prog) => {
                                if prog.in_progress {
                                    cover_sync.set(Some(prog));
                                } else {
                                    cover_sync.set(None);
                                    let b = backend_ev.clone();
                                    if let Ok(Ok(stats)) =
                                        tokio::task::spawn_blocking(move || b.get_cover_cache_stats())
                                            .await
                                    {
                                        cache_stats.set(Some(stats));
                                    }
                                }
                            }
                            AppEvent::GamesScanned {
                                games: fresh_games,
                                scanned_at,
                            } => {
                                games.set(fresh_games.into_iter().map(Arc::new).collect());
                                last_scan_at.set(Some(scanned_at));
                            }
                            AppEvent::UpdateAvailable(info) => {
                                available_update.set(Some(info));
                                let b = backend_ev.clone();
                                if let Ok(Ok((_, fresh_settings, _, _))) =
                                    tokio::task::spawn_blocking(move || b.get_initial_state_fast())
                                        .await
                                {
                                    settings.set(fresh_settings);
                                }
                            }
                            AppEvent::TrayRestoreWindow => {
                                let w = dioxus_desktop::window();
                                let _ = w.webview.set_visible(true);
                                w.set_visible(true);
                                w.set_minimized(false);
                                w.set_focus();
                                if *webview_suspended.read() {
                                    webview_suspended.set(false);
                                }
                            }
                            AppEvent::TrayRequestScan => {
                                if !*scanning.read() {
                                    scanning.set(true);
                                    let b = backend_ev.clone();
                                    let res = tokio::task::spawn_blocking(move || {
                                        let r = b.scan_games();
                                        let d = b.get_disks();
                                        (r, d)
                                    })
                                    .await;
                                    scanning.set(false);
                                    if let Ok((Ok(scan_res), fresh_disks)) = res {
                                        games.set(
                                            scan_res.games.into_iter().map(Arc::new).collect(),
                                        );
                                        last_scan_at.set(Some(scan_res.scanned_at));
                                        if *disks.read() != fresh_disks {
                                            disks.set(fresh_disks);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });
    }

    // 2. Async initial disk load + low-frequency background telemetry (only when window is visible)
    {
        let backend_disks = backend.clone();
        use_future(move || {
            let backend_disks = backend_disks.clone();
            async move {
                // Immediate async fetch right after first mount
                let b0 = backend_disks.clone();
                if let Ok(initial_disks) =
                    tokio::task::spawn_blocking(move || b0.get_disks()).await
                {
                    disks.set(initial_disks);
                }

                let mut elapsed_secs: u64 = 0;
                loop {
                    let sleep_ms = if *webview_suspended.read() { 500 } else { 5000 };
                    tokio::time::sleep(Duration::from_millis(sleep_ms)).await;

                    let w = dioxus_desktop::window();
                    let is_visible = w.is_visible();
                    if !is_visible {
                        continue;
                    }

                    // Safeguard: if OS/single-instance restored the outer window while WebView2 was suspended, restore WebView2 too
                    if *webview_suspended.read() {
                        let _ = w.webview.set_visible(true);
                        webview_suspended.set(false);
                    }

                    elapsed_secs = elapsed_secs.wrapping_add(5);

                    // Check OS theme every 5s ONLY when in "auto" mode and ONLY mutate on actual change
                    if settings.read().interface.theme_mode == "auto" {
                        let detected = read_windows_system_theme();
                        if *system_theme.read() != detected {
                            system_theme.set(detected);
                        }
                    }

                    // Refresh disk space every 60s and ONLY mutate signal if values changed
                    if elapsed_secs % 60 == 0 {
                        let b = backend_disks.clone();
                        if let Ok(fresh) =
                            tokio::task::spawn_blocking(move || b.get_disks()).await
                        {
                            if *disks.read() != fresh {
                                disks.set(fresh);
                            }
                        }
                    }
                }
            }
        });
    }

    // Memoized dynamic theme CSS — recomputed ONLY when interface settings or OS theme change!
    let theme_memo = use_memo(move || {
        let s = settings.read();
        let eff = if s.interface.theme_mode == "auto" {
            *system_theme.read()
        } else {
            resolve_effective_theme(&s.interface.theme_mode)
        };
        let css = build_dynamic_theme_css(&s.interface, eff);
        (eff, css)
    });
    let (effective_theme, dynamic_theme_css) = theme_memo.read().clone();

    let cur_tab = *active_tab.read();
    let cur_search_input = search_input.read().clone();

    // Memoized sidebar counts & running games — recomputes ONLY when `games` changes!
    let sidebar_stats_memo = use_memo(move || {
        let cur = games.read();
        let total = cur.len();
        let installed = cur.iter().filter(|g| g.is_installed).count();
        let favs = cur.iter().filter(|g| g.is_favorite).count();
        let running: Vec<Arc<Game>> = cur.iter().filter(|g| g.is_running).cloned().collect();
        (total, installed, favs, running)
    });
    let (total_games, installed_count, favorites_count, running_games) =
        sidebar_stats_memo.read().clone();

    let selected_game: Option<Arc<Game>> = {
        let sel_id = selected_game_id.read();
        sel_id
            .as_ref()
            .and_then(|id| games.read().iter().find(|g| &g.id == id).cloned())
    };

    // Action handlers (heavy I/O offloaded off the UI main thread)
    let do_scan = {
        let b = backend.clone();
        move |_| {
            if *scanning.read() {
                return;
            }
            scanning.set(true);
            let b = b.clone();
            spawn(async move {
                let res = tokio::task::spawn_blocking(move || {
                    let s = b.scan_games();
                    let d = b.get_disks();
                    (s, d)
                })
                .await;
                scanning.set(false);
                match res {
                    Ok((Ok(r), fresh_disks)) => {
                        let msg = format!(
                            "Varredura concluída: {} jogo(s) na biblioteca ({} novo(s)).",
                            r.total_found, r.newly_added
                        );
                        games.set(r.games.into_iter().map(Arc::new).collect());
                        last_scan_at.set(Some(r.scanned_at));
                        if *disks.read() != fresh_disks {
                            disks.set(fresh_disks);
                        }
                        push_toast(msg, false);
                    }
                    Ok((Err(e), _)) => push_toast(format!("Falha ao escanear jogos: {}", e), true),
                    Err(e) => push_toast(format!("Erro interno no scanner: {}", e), true),
                }
            });
        }
    };

    let do_refresh_disks = {
        let b = backend.clone();
        move |_| {
            refreshing_disks.set(true);
            let b = b.clone();
            spawn(async move {
                if let Ok(fresh) = tokio::task::spawn_blocking(move || b.get_disks()).await {
                    disks.set(fresh);
                }
                refreshing_disks.set(false);
            });
        }
    };

    let do_play_game = {
        let b = backend.clone();
        move |game: Arc<Game>| {
            let b = b.clone();
            let gid = game.id.clone();
            let gtitle = game.title.clone();
            spawn(async move {
                match tokio::task::spawn_blocking(move || b.launch_game(&gid)).await {
                    Ok(Ok(_)) => push_toast(
                        format!("Iniciando \"{}\"... Contador de horas monitorando.", gtitle),
                        false,
                    ),
                    Ok(Err(e)) => push_toast(e, true),
                    Err(e) => push_toast(format!("Erro ao iniciar jogo: {}", e), true),
                }
            });
        }
    };

    let do_toggle_fav = {
        let b = backend.clone();
        move |game: Arc<Game>| {
            // Optimistic immediate UI feedback + non-blocking disk persist
            let gid = game.id.clone();
            {
                let mut cur = games.write();
                if let Some(slot) = cur.iter_mut().find(|g| g.id == gid) {
                    let g = Arc::make_mut(slot);
                    g.is_favorite = !g.is_favorite;
                }
            }
            let b = b.clone();
            spawn(async move {
                match tokio::task::spawn_blocking(move || b.toggle_favorite(&gid)).await {
                    Ok(Ok(updated)) => {
                        let mut cur = games.write();
                        if let Some(slot) = cur.iter_mut().find(|g| g.id == updated.id) {
                            *slot = Arc::new(updated);
                        }
                    }
                    Ok(Err(e)) => push_toast(format!("Erro ao atualizar favorito: {}", e), true),
                    Err(e) => push_toast(format!("Erro ao atualizar favorito: {}", e), true),
                }
            });
        }
    };

    let do_open_folder = {
        let b = backend.clone();
        move |game: Arc<Game>| {
            let p = if game.executable_path.is_empty() {
                game.install_dir.clone()
            } else {
                game.executable_path.clone()
            };
            let b = b.clone();
            spawn(async move {
                if let Ok(Err(e)) =
                    tokio::task::spawn_blocking(move || b.open_game_folder(&p)).await
                {
                    push_toast(e, true);
                }
            });
        }
    };

    let do_remove_game = {
        let b = backend.clone();
        move |game: Arc<Game>| {
            let b = b.clone();
            let gid = game.id.clone();
            let gtitle = game.title.clone();
            spawn(async move {
                match tokio::task::spawn_blocking(move || b.remove_game(&gid)).await {
                    Ok(Ok(())) => {
                        games.write().retain(|g| g.id != game.id);
                        if selected_game_id.read().as_deref() == Some(game.id.as_str()) {
                            selected_game_id.set(None);
                        }
                        push_toast(format!("\"{}\" removido da biblioteca.", gtitle), false);
                    }
                    Ok(Err(e)) => push_toast(format!("Erro ao remover jogo: {}", e), true),
                    Err(e) => push_toast(format!("Erro ao remover jogo: {}", e), true),
                }
            });
        }
    };

    let do_update_game = {
        let b = backend.clone();
        move |input: UpdateGameInput| {
            let b = b.clone();
            spawn(async move {
                match tokio::task::spawn_blocking(move || b.update_game(input)).await {
                    Ok(Ok(updated)) => {
                        let title = updated.title.clone();
                        let mut cur = games.write();
                        if let Some(slot) = cur.iter_mut().find(|g| g.id == updated.id) {
                            *slot = Arc::new(updated);
                        }
                        push_toast(format!("Alterações salvas para \"{}\".", title), false);
                    }
                    Ok(Err(e)) => push_toast(e, true),
                    Err(e) => push_toast(format!("Erro ao salvar jogo: {}", e), true),
                }
            });
        }
    };

    let do_add_manual = {
        let b = backend.clone();
        move |input: AddManualGameInput| {
            let b = b.clone();
            spawn(async move {
                match tokio::task::spawn_blocking(move || b.add_manual_game(input)).await {
                    Ok(Ok(created)) => {
                        let title = created.title.clone();
                        games.write().insert(0, Arc::new(created));
                        add_modal_error.set(None);
                        add_modal_open.set(false);
                        push_toast(format!("\"{}\" adicionado à biblioteca!", title), false);
                    }
                    Ok(Err(e)) => {
                        add_modal_error.set(Some(e));
                    }
                    Err(e) => {
                        add_modal_error.set(Some(format!("Erro ao adicionar jogo: {}", e)));
                    }
                }
            });
        }
    };

    // Debounced async settings persistence: instant UI updates (60 FPS sliders) + coalesced disk write
    let do_update_settings = {
        let b = backend.clone();
        move |mut next: AppSettings| {
            next.interface.sanitize();
            if next.interface.theme_mode == "auto" {
                let detected = read_windows_system_theme();
                if *system_theme.read() != detected {
                    system_theme.set(detected);
                }
            }
            settings.set(next.clone());

            let seq = *settings_save_seq.read() + 1;
            settings_save_seq.set(seq);
            let b = b.clone();
            spawn(async move {
                tokio::time::sleep(Duration::from_millis(200)).await;
                if *settings_save_seq.read() != seq {
                    return;
                }
                match tokio::task::spawn_blocking(move || b.update_settings(next)).await {
                    Ok(Ok(_)) => {}
                    Ok(Err(e)) => push_toast(format!("Erro ao salvar configuração: {}", e), true),
                    Err(e) => push_toast(format!("Erro ao salvar configuração: {}", e), true),
                }
            });
        }
    };

    let do_cycle_theme = {
        let b = backend.clone();
        move |_| {
            let mut next = settings.read().clone();
            let next_mode = match next.interface.theme_mode.as_str() {
                "dark" => "light",
                "light" => "auto",
                _ => "dark",
            };
            next.theme = next_mode.to_string();
            next.interface.theme_mode = next_mode.to_string();
            if next_mode == "auto" {
                system_theme.set(read_windows_system_theme());
            }
            settings.set(next.clone());
            let b = b.clone();
            spawn(async move {
                let _ = tokio::task::spawn_blocking(move || b.update_settings(next)).await;
            });
        }
    };

    let do_fetch_missing = {
        let b = backend.clone();
        move |force: bool| {
            let started = b.fetch_missing_covers(force);
            if started {
                push_toast(
                    "Buscando capas de alta resolução em segundo plano...".to_string(),
                    false,
                );
            } else {
                push_toast(
                    "Uma atualização de capas já está em andamento.".to_string(),
                    false,
                );
            }
        }
    };

    let do_fetch_single_cover = {
        let b = backend.clone();
        move |game: Arc<Game>| {
            fetching_single_cover.set(true);
            let b = b.clone();
            let gid = game.id.clone();
            spawn(async move {
                let res =
                    tokio::task::spawn_blocking(move || b.fetch_game_cover(&gid, true)).await;
                fetching_single_cover.set(false);
                match res {
                    Ok(Ok(updated)) => {
                        let msg = format!(
                            "Capa atualizada para \"{}\" ({}×{} px).",
                            updated.title,
                            updated
                                .cover_width
                                .map(|v| v.to_string())
                                .unwrap_or_else(|| "?".into()),
                            updated
                                .cover_height
                                .map(|v| v.to_string())
                                .unwrap_or_else(|| "?".into())
                        );
                        let mut cur = games.write();
                        if let Some(slot) = cur.iter_mut().find(|g| g.id == updated.id) {
                            *slot = Arc::new(updated);
                        }
                        push_toast(msg, false);
                    }
                    Ok(Err(e)) => push_toast(e, true),
                    Err(e) => push_toast(format!("Erro ao buscar capa: {}", e), true),
                }
            });
        }
    };

    let do_set_manual_cover = {
        let b = backend.clone();
        move |(game, path): (Arc<Game>, String)| {
            let b = b.clone();
            let gid = game.id.clone();
            spawn(async move {
                match tokio::task::spawn_blocking(move || b.set_manual_cover(&gid, &path)).await {
                    Ok(Ok(updated)) => {
                        let title = updated.title.clone();
                        let mut cur = games.write();
                        if let Some(slot) = cur.iter_mut().find(|g| g.id == updated.id) {
                            *slot = Arc::new(updated);
                        }
                        push_toast(format!("Capa personalizada salva para \"{}\".", title), false);
                    }
                    Ok(Err(e)) => push_toast(e, true),
                    Err(e) => push_toast(format!("Erro ao salvar capa: {}", e), true),
                }
            });
        }
    };

    let do_clear_manual_cover = {
        let b = backend.clone();
        move |game: Arc<Game>| {
            let b = b.clone();
            let gid = game.id.clone();
            spawn(async move {
                match tokio::task::spawn_blocking(move || b.clear_manual_cover(&gid)).await {
                    Ok(Ok(updated)) => {
                        let title = updated.title.clone();
                        let mut cur = games.write();
                        if let Some(slot) = cur.iter_mut().find(|g| g.id == updated.id) {
                            *slot = Arc::new(updated);
                        }
                        push_toast(format!("Capa manual removida de \"{}\".", title), false);
                    }
                    Ok(Err(e)) => push_toast(e, true),
                    Err(e) => push_toast(format!("Erro ao remover capa: {}", e), true),
                }
            });
        }
    };

    let do_clear_cache = {
        let b = backend.clone();
        move |_| {
            clearing_cache.set(true);
            let b = b.clone();
            spawn(async move {
                let res = tokio::task::spawn_blocking(move || {
                    let removed = b.clear_cover_cache();
                    let stats = b.get_cover_cache_stats().ok();
                    (removed, stats)
                })
                .await;
                clearing_cache.set(false);
                match res {
                    Ok((Ok(removed), stats)) => {
                        if let Some(st) = stats {
                            cache_stats.set(Some(st));
                        }
                        push_toast(
                            format!(
                                "Cache de capas limpo ({} arquivo(s) removido(s)). Capas manuais foram preservadas.",
                                removed
                            ),
                            false,
                        );
                    }
                    Ok((Err(e), _)) => push_toast(format!("Erro ao limpar cache: {}", e), true),
                    Err(e) => push_toast(format!("Erro ao limpar cache: {}", e), true),
                }
            });
        }
    };

    let do_save_sgdb_key = {
        let b = backend.clone();
        move |key: String| {
            let b = b.clone();
            spawn(async move {
                let res = tokio::task::spawn_blocking(move || {
                    let saved = b.set_steamgriddb_api_key(&key);
                    let stats = b.get_cover_cache_stats().ok();
                    (saved, stats)
                })
                .await;
                match res {
                    Ok((Ok(has_key), stats)) => {
                        if let Some(st) = stats {
                            cache_stats.set(Some(st));
                        }
                        push_toast(
                            if has_key {
                                "Chave SteamGridDB salva localmente com segurança no backend Rust."
                                    .to_string()
                            } else {
                                "Chave SteamGridDB removida.".to_string()
                            },
                            false,
                        );
                    }
                    Ok((Err(e), _)) => push_toast(format!("Erro ao salvar chave: {}", e), true),
                    Err(e) => push_toast(format!("Erro ao salvar chave: {}", e), true),
                }
            });
        }
    };

    let do_refresh_cache_stats = {
        let b = backend.clone();
        move |_| {
            let b = b.clone();
            spawn(async move {
                if let Ok(Ok(stats)) =
                    tokio::task::spawn_blocking(move || b.get_cover_cache_stats()).await
                {
                    cache_stats.set(Some(stats));
                }
            });
        }
    };

    let do_open_data_folder = {
        let b = backend.clone();
        move |_| {
            let p = data_path.read().clone();
            if !p.is_empty() {
                let b = b.clone();
                spawn(async move {
                    let _ = tokio::task::spawn_blocking(move || b.open_game_folder(&p)).await;
                });
            }
        }
    };

    let do_check_updates = {
        let b = backend.clone();
        move |_| {
            if *checking_updates.read() {
                return;
            }
            checking_updates.set(true);
            let b = b.clone();
            spawn(async move {
                let res = tokio::task::spawn_blocking(move || b.check_for_updates_now()).await;
                checking_updates.set(false);
                match res {
                    Ok(Ok(UpdateCheckOutcome::UpdateAvailable(info))) => {
                        available_update.set(Some(info));
                    }
                    Ok(Ok(UpdateCheckOutcome::UpToDate {
                        current_version, ..
                    })) => {
                        push_toast(
                            format!("Você já está na versão mais recente ({}).", current_version),
                            false,
                        );
                    }
                    Ok(Err(e)) => push_toast(e, true),
                    Err(e) => push_toast(format!("Erro ao verificar atualizações: {}", e), true),
                }
            });
        }
    };

    let do_simulate_update: Option<EventHandler<()>> = {
        #[cfg(feature = "debug-updater")]
        {
            Some(EventHandler::new(move |_| {
                available_update.set(Some(crate::updater::build_simulated_update()));
            }))
        }
        #[cfg(not(feature = "debug-updater"))]
        {
            None
        }
    };

    let do_skip_update = {
        let b = backend.clone();
        move |ver: String| {
            let b = b.clone();
            let ver_bg = ver.clone();
            available_update.set(None);
            spawn(async move {
                let _ = tokio::task::spawn_blocking(move || b.skip_update_version(&ver_bg)).await;
            });
            push_toast(
                format!("Atualização {} ignorada até a próxima versão.", ver),
                false,
            );
        }
    };

    let do_open_github = {
        let b = backend.clone();
        move |url: String| {
            let b = b.clone();
            spawn(async move {
                if let Ok(Err(e)) =
                    tokio::task::spawn_blocking(move || b.open_external_url(&url)).await
                {
                    push_toast(e, true);
                }
            });
        }
    };

    let shell_cls = if *is_maximized.read() {
        "nexus-shell is-maximized"
    } else {
        "nexus-shell"
    };
    let theme_mode_str = settings.read().interface.theme_mode.clone();

    rsx! {
        style { "{dynamic_theme_css}" }

        div {
            class: "nexus-root",
            "data-theme": "{effective_theme}",
            tabindex: "0",
            onkeydown: move |e| {
                let mods = e.modifiers();
                if mods.ctrl() && !mods.alt() {
                    match e.key() {
                        Key::Character(ref ch) if ch == "1" => active_tab.set(NavTab::Home),
                        Key::Character(ref ch) if ch == "2" => active_tab.set(NavTab::Library),
                        Key::Character(ref ch) if ch == "3" => active_tab.set(NavTab::Installed),
                        Key::Character(ref ch) if ch == "4" => active_tab.set(NavTab::Favorites),
                        Key::Character(ref ch) if ch == "5" => active_tab.set(NavTab::Settings),
                        _ => {}
                    }
                } else if e.key() == Key::Escape {
                    add_modal_open.set(false);
                    selected_game_id.set(None);
                    available_update.set(None);
                }
            },

            div { class: "{shell_cls}",
                Sidebar {
                    active_tab: cur_tab,
                    on_select_tab: move |t| active_tab.set(t),
                    disks: disks.read().clone(),
                    on_refresh_disks: do_refresh_disks,
                    refreshing_disks: *refreshing_disks.read(),
                    total_games,
                    installed_count,
                    favorites_count,
                    running_games_count: running_games.len(),
                    active_game_title: running_games.first().map(|g| g.title.clone()),
                }

                div { class: "nexus-main",
                    TopBar {
                        search_query: cur_search_input,
                        on_search_change: move |q: String| {
                            let non_empty = !q.trim().is_empty();
                            search_input.set(q.clone());
                            if non_empty && *active_tab.read() == NavTab::Settings {
                                active_tab.set(NavTab::Library);
                            }
                            let seq = *search_debounce_seq.read() + 1;
                            search_debounce_seq.set(seq);
                            if !non_empty {
                                debounced_search.set(String::new());
                            } else {
                                spawn(async move {
                                    tokio::time::sleep(Duration::from_millis(120)).await;
                                    if *search_debounce_seq.read() == seq {
                                        debounced_search.set(q);
                                    }
                                });
                            }
                        },
                        theme_mode: theme_mode_str,
                        effective_theme: effective_theme.to_string(),
                        on_cycle_theme_mode: do_cycle_theme,
                        on_open_add_modal: move |_| {
                            add_modal_error.set(None);
                            add_modal_open.set(true);
                        },
                        on_scan_now: do_scan.clone(),
                        scanning: *scanning.read(),
                        cover_sync: cover_sync.read().clone(),
                        is_maximized: *is_maximized.read(),
                        on_toggle_maximize: move |_| {
                            let w = dioxus_desktop::window();
                            let next = !w.is_maximized();
                            w.set_maximized(next);
                            is_maximized.set(next);
                        },
                        on_close_window: move |_| {
                            let min_to_tray = settings.read().minimize_to_tray;
                            let w = dioxus_desktop::window();
                            if min_to_tray {
                                // Low-memory tray economy mode: suspend WebView2 compositing, drop LRU cache & trim working set
                                let _ = w.webview.set_visible(false);
                                w.set_visible(false);
                                webview_suspended.set(true);
                                crate::clear_runtime_asset_cache();
                                crate::trim_process_working_set();
                            } else {
                                w.close();
                            }
                        },
                        running_games: running_games.clone(),
                        last_scan_at: last_scan_at.read().clone(),
                        on_simulate_update: do_simulate_update,
                    }

                    main { class: "nexus-stage",
                        match cur_tab {
                            NavTab::Home => rsx! {
                                HomeView {
                                    games,
                                    search_query: debounced_search,
                                    on_play_game: do_play_game.clone(),
                                    on_select_game: move |g: Arc<Game>| selected_game_id.set(Some(g.id.clone())),
                                    on_toggle_favorite: do_toggle_fav.clone(),
                                    on_open_add_modal: move |_| {
                                        add_modal_error.set(None);
                                        add_modal_open.set(true);
                                    },
                                    on_scan_now: do_scan.clone(),
                                    on_go_to_library: move |_| active_tab.set(NavTab::Library),
                                    scanning: *scanning.read(),
                                }
                            },
                            NavTab::Library => rsx! {
                                LibraryView {
                                    games,
                                    search_query: debounced_search,
                                    on_play_game: do_play_game.clone(),
                                    on_select_game: move |g: Arc<Game>| selected_game_id.set(Some(g.id.clone())),
                                    on_toggle_favorite: do_toggle_fav.clone(),
                                }
                            },
                            NavTab::Installed => rsx! {
                                InstalledView {
                                    games,
                                    global_search: debounced_search,
                                    on_play_game: do_play_game.clone(),
                                    on_select_game: move |g: Arc<Game>| selected_game_id.set(Some(g.id.clone())),
                                    on_toggle_favorite: do_toggle_fav.clone(),
                                    on_open_folder: do_open_folder.clone(),
                                    on_remove_game: do_remove_game.clone(),
                                }
                            },
                            NavTab::Favorites => rsx! {
                                FavoritesView {
                                    games,
                                    search_query: debounced_search,
                                    on_play_game: do_play_game.clone(),
                                    on_select_game: move |g: Arc<Game>| selected_game_id.set(Some(g.id.clone())),
                                    on_toggle_favorite: do_toggle_fav.clone(),
                                    on_go_to_library: move |_| active_tab.set(NavTab::Library),
                                }
                            },
                            NavTab::Settings => rsx! {
                                SettingsView {
                                    settings: settings.read().clone(),
                                    on_update_settings: do_update_settings,
                                    on_scan_now: do_scan,
                                    on_fetch_missing_covers: do_fetch_missing,
                                    on_clear_cache: do_clear_cache,
                                    on_save_sgdb_key: do_save_sgdb_key,
                                    on_open_data_folder: do_open_data_folder,
                                    on_refresh_cache_stats: do_refresh_cache_stats,
                                    on_check_updates: do_check_updates,
                                    on_simulate_update: do_simulate_update,
                                    checking_updates: *checking_updates.read(),
                                    scanning: *scanning.read(),
                                    clearing_cache: *clearing_cache.read(),
                                    cover_sync: cover_sync.read().clone(),
                                    cache_stats: cache_stats.read().clone(),
                                    last_scan_at: last_scan_at.read().clone(),
                                    data_path: data_path.read().clone(),
                                    games,
                                    initial_section: *settings_section.read(),
                                    on_notify: move |(msg, is_err): (String, bool)| push_toast(msg, is_err),
                                }
                            },
                        }
                    }
                }
            }

            if *add_modal_open.read() {
                AddGameModal {
                    on_close: move |_| add_modal_open.set(false),
                    on_submit: do_add_manual,
                    external_error: add_modal_error.read().clone(),
                }
            }

            if let Some(sel_game) = selected_game {
                GameDetailDrawer {
                    game: sel_game,
                    on_close: move |_| selected_game_id.set(None),
                    on_play: do_play_game,
                    on_toggle_favorite: do_toggle_fav,
                    on_open_folder: do_open_folder,
                    on_save: do_update_game,
                    on_remove: do_remove_game,
                    on_fetch_cover_online: do_fetch_single_cover,
                    on_set_manual_cover: do_set_manual_cover,
                    on_clear_manual_cover: do_clear_manual_cover,
                    fetching_cover: *fetching_single_cover.read(),
                }
            }

            if let Some(upd_info) = available_update.read().clone() {
                UpdateModal {
                    info: upd_info,
                    on_close: move |_| available_update.set(None),
                    on_skip_version: do_skip_update,
                    on_open_github: do_open_github,
                }
            }

            if let Some(ref t) = *toast.read() {
                div {
                    class: if t.is_error { "toast-banner error" } else { "toast-banner" },
                    role: "status",
                    "{t.message}"
                }
            }
        }
    }
}
