use crate::backend::NexusBackend;
use crate::events::AppEvent;
use crate::models::{
    AddManualGameInput, AppSettings, CoverCacheStats, CoverSyncProgressPayload, DiskInfo, Game,
    UpdateGameInput,
};
use crate::theme_engine::{build_dynamic_theme_css, resolve_effective_theme};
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
use std::time::Duration;

const LIQUID_GLASS_CSS: &str = include_str!("../../assets/styles/liquid-glass.css");

#[derive(Clone, PartialEq)]
struct ToastState {
    message: String,
    is_error: bool,
    id: u64,
}

#[component]
pub fn NexusApp() -> Element {
    let backend = use_context::<NexusBackend>();

    let initial_boot = backend.get_bootstrap_state().ok();
    let initial_tab_env = NexusBackend::get_initial_tab();

    let (init_tab, init_sec) = match initial_tab_env.as_deref() {
        Some("library") => (NavTab::Library, SettingsSection::General),
        Some("installed") => (NavTab::Installed, SettingsSection::General),
        Some("favorites") => (NavTab::Favorites, SettingsSection::General),
        Some("settings") => (NavTab::Settings, SettingsSection::General),
        Some("settings:interface") => (NavTab::Settings, SettingsSection::Interface),
        _ => (NavTab::Home, SettingsSection::General),
    };

    let (init_games, init_disks, init_settings, init_last_scan, init_data_path) = match initial_boot
    {
        Some(b) => (b.games, b.disks, b.settings, b.last_scan_at, b.data_path),
        None => (Vec::new(), Vec::new(), AppSettings::default(), None, String::new()),
    };

    let mut active_tab = use_signal(move || init_tab);
    let settings_section = use_signal(move || init_sec);
    let mut games = use_signal(move || init_games);
    let mut disks = use_signal(move || init_disks);
    let mut settings = use_signal(move || init_settings);
    let mut last_scan_at = use_signal(move || init_last_scan);
    let data_path = use_signal(move || init_data_path);

    let mut search_query = use_signal(String::new);
    let mut scanning = use_signal(|| false);
    let mut cover_sync = use_signal(|| Option::<CoverSyncProgressPayload>::None);
    let mut cache_stats = use_signal(|| Option::<CoverCacheStats>::None);
    let mut clearing_cache = use_signal(|| false);
    let mut fetching_single_cover = use_signal(|| false);
    let mut refreshing_disks = use_signal(|| false);
    let mut is_maximized = use_signal(|| dioxus::desktop::window().is_maximized());
    let mut add_modal_open = use_signal(|| false);
    let mut add_modal_error = use_signal(|| Option::<String>::None);
    let mut selected_game_id = use_signal(|| Option::<String>::None);
    let mut available_update = use_signal(|| Option::<UpdateInfo>::None);
    let mut checking_updates = use_signal(|| false);
    let mut toast = use_signal(|| Option::<ToastState>::None);
    let mut toast_seq = use_signal(|| 0u64);
    let mut os_theme_tick = use_signal(|| 0u64);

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

    // Background event loop in native Rust: drains playtime ticks, async cover downloads, tray actions & refreshes disks/OS theme
    {
        let backend_ev = backend.clone();
        use_future(move || {
            let backend_ev = backend_ev.clone();
            async move {
                let mut tick_count: u64 = 0;
                loop {
                    tokio::time::sleep(Duration::from_millis(180)).await;
                    tick_count = tick_count.wrapping_add(1);

                    // Drain live backend events emitted from Rust worker threads
                    let batch = backend_ev.events.drain();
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

                                let mut cur = games.write();
                                for g in cur.iter_mut() {
                                    let running_now = active_set.contains(&g.id);
                                    if let Some(upd) = update_map.get(&g.id) {
                                        g.playtime_seconds = upd.playtime_seconds;
                                        g.current_session_seconds = upd.current_session_seconds;
                                        if upd.last_played.is_some() {
                                            g.last_played = upd.last_played.clone();
                                        }
                                        g.is_running = upd.is_running;
                                    } else if g.is_running != running_now {
                                        g.is_running = running_now;
                                        if !running_now {
                                            g.current_session_seconds = 0;
                                        }
                                    }
                                }
                            }
                            AppEvent::CoverUpdated(payload) => {
                                let mut cur = games.write();
                                if let Some(g) = cur.iter_mut().find(|x| x.id == payload.game_id) {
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
                                    if let Ok(stats) = backend_ev.get_cover_cache_stats() {
                                        cache_stats.set(Some(stats));
                                    }
                                }
                            }
                            AppEvent::UpdateAvailable(info) => {
                                available_update.set(Some(info));
                                if let Ok(boot) = backend_ev.get_bootstrap_state() {
                                    settings.set(boot.settings);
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
                                        games.set(scan_res.games);
                                        last_scan_at.set(Some(scan_res.scanned_at));
                                        disks.set(fresh_disks);
                                    }
                                }
                            }
                        }
                    }

                    // Every ~3s: check if OS dark/light theme changed when in "auto" mode
                    if tick_count % 17 == 0 && settings.read().interface.theme_mode == "auto" {
                        let next_t = *os_theme_tick.read() + 1;
                        os_theme_tick.set(next_t);
                    }

                    // Every ~30s: refresh SSD/HD storage telemetry
                    if tick_count % 166 == 0 {
                        let b = backend_ev.clone();
                        if let Ok(fresh) =
                            tokio::task::spawn_blocking(move || b.get_disks()).await
                        {
                            disks.set(fresh);
                        }
                    }
                }
            }
        });
    }

    let _os_tick_dep = *os_theme_tick.read();
    let current_settings = settings.read().clone();
    let effective_theme = resolve_effective_theme(&current_settings.interface.theme_mode);
    let dynamic_theme_css = build_dynamic_theme_css(&current_settings.interface, effective_theme);

    let games_list = games.read().clone();
    let disks_list: Vec<DiskInfo> = disks.read().clone();
    let running_games: Vec<Game> = games_list.iter().filter(|g| g.is_running).cloned().collect();
    let installed_count = games_list.iter().filter(|g| g.is_installed).count();
    let favorites_count = games_list.iter().filter(|g| g.is_favorite).count();
    let selected_game = selected_game_id
        .read()
        .as_ref()
        .and_then(|id| games_list.iter().find(|g| &g.id == id).cloned());

    let q_home = search_query.read().trim().to_lowercase();
    let filtered_home_games: Vec<Game> = if q_home.is_empty() {
        games_list.clone()
    } else {
        games_list
            .iter()
            .filter(|g| {
                g.title.to_lowercase().contains(&q_home)
                    || g.category.to_lowercase().contains(&q_home)
                    || g.executable_name.to_lowercase().contains(&q_home)
            })
            .cloned()
            .collect()
    };

    // Action handlers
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
                        games.set(r.games);
                        last_scan_at.set(Some(r.scanned_at));
                        disks.set(fresh_disks);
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
        move |game: Game| match b.launch_game(&game.id) {
            Ok(_) => push_toast(
                format!("Iniciando \"{}\"... Contador de horas monitorando.", game.title),
                false,
            ),
            Err(e) => push_toast(e, true),
        }
    };

    let do_toggle_fav = {
        let b = backend.clone();
        move |game: Game| match b.toggle_favorite(&game.id) {
            Ok(updated) => {
                let mut cur = games.write();
                if let Some(slot) = cur.iter_mut().find(|g| g.id == updated.id) {
                    *slot = updated;
                }
            }
            Err(e) => push_toast(format!("Erro ao atualizar favorito: {}", e), true),
        }
    };

    let do_open_folder = {
        let b = backend.clone();
        move |game: Game| {
            let p = if game.executable_path.is_empty() {
                game.install_dir.as_str()
            } else {
                game.executable_path.as_str()
            };
            if let Err(e) = b.open_game_folder(p) {
                push_toast(e, true);
            }
        }
    };

    let do_remove_game = {
        let b = backend.clone();
        move |game: Game| match b.remove_game(&game.id) {
            Ok(()) => {
                games.write().retain(|g| g.id != game.id);
                if selected_game_id.read().as_deref() == Some(game.id.as_str()) {
                    selected_game_id.set(None);
                }
                push_toast(format!("\"{}\" removido da biblioteca.", game.title), false);
            }
            Err(e) => push_toast(format!("Erro ao remover jogo: {}", e), true),
        }
    };

    let do_update_game = {
        let b = backend.clone();
        move |input: UpdateGameInput| match b.update_game(input) {
            Ok(updated) => {
                let title = updated.title.clone();
                let mut cur = games.write();
                if let Some(slot) = cur.iter_mut().find(|g| g.id == updated.id) {
                    *slot = updated;
                }
                push_toast(format!("Alterações salvas para \"{}\".", title), false);
            }
            Err(e) => push_toast(e, true),
        }
    };

    let do_add_manual = {
        let b = backend.clone();
        move |input: AddManualGameInput| match b.add_manual_game(input) {
            Ok(created) => {
                let title = created.title.clone();
                games.write().insert(0, created);
                add_modal_error.set(None);
                add_modal_open.set(false);
                push_toast(format!("\"{}\" adicionado à biblioteca!", title), false);
            }
            Err(e) => {
                add_modal_error.set(Some(e));
            }
        }
    };

    let do_update_settings = {
        let b = backend.clone();
        move |next: AppSettings| {
            settings.set(next.clone());
            match b.update_settings(next) {
                Ok(persisted) => settings.set(persisted),
                Err(e) => push_toast(format!("Erro ao salvar configuração: {}", e), true),
            }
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
            settings.set(next.clone());
            if let Ok(persisted) = b.update_settings(next) {
                settings.set(persisted);
            }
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
        move |game: Game| {
            fetching_single_cover.set(true);
            let b = b.clone();
            let gid = game.id.clone();
            spawn(async move {
                let res = tokio::task::spawn_blocking(move || b.fetch_game_cover(&gid, true)).await;
                fetching_single_cover.set(false);
                match res {
                    Ok(Ok(updated)) => {
                        let msg = format!(
                            "Capa atualizada para \"{}\" ({}×{} px).",
                            updated.title,
                            updated.cover_width.map(|v| v.to_string()).unwrap_or_else(|| "?".into()),
                            updated.cover_height.map(|v| v.to_string()).unwrap_or_else(|| "?".into())
                        );
                        let mut cur = games.write();
                        if let Some(slot) = cur.iter_mut().find(|g| g.id == updated.id) {
                            *slot = updated;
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
        move |(game, path): (Game, String)| match b.set_manual_cover(&game.id, &path) {
            Ok(updated) => {
                let title = updated.title.clone();
                let mut cur = games.write();
                if let Some(slot) = cur.iter_mut().find(|g| g.id == updated.id) {
                    *slot = updated;
                }
                push_toast(format!("Capa personalizada salva para \"{}\".", title), false);
            }
            Err(e) => push_toast(e, true),
        }
    };

    let do_clear_manual_cover = {
        let b = backend.clone();
        move |game: Game| match b.clear_manual_cover(&game.id) {
            Ok(updated) => {
                let title = updated.title.clone();
                let mut cur = games.write();
                if let Some(slot) = cur.iter_mut().find(|g| g.id == updated.id) {
                    *slot = updated;
                }
                push_toast(format!("Capa manual removida de \"{}\".", title), false);
            }
            Err(e) => push_toast(e, true),
        }
    };

    let do_clear_cache = {
        let b = backend.clone();
        move |_| {
            clearing_cache.set(true);
            let res = b.clear_cover_cache();
            if let Ok(stats) = b.get_cover_cache_stats() {
                cache_stats.set(Some(stats));
            }
            clearing_cache.set(false);
            match res {
                Ok(removed) => push_toast(
                    format!(
                        "Cache de capas limpo ({} arquivo(s) removido(s)). Capas manuais foram preservadas.",
                        removed
                    ),
                    false,
                ),
                Err(e) => push_toast(format!("Erro ao limpar cache: {}", e), true),
            }
        }
    };

    let do_save_sgdb_key = {
        let b = backend.clone();
        move |key: String| match b.set_steamgriddb_api_key(&key) {
            Ok(has_key) => {
                if let Ok(stats) = b.get_cover_cache_stats() {
                    cache_stats.set(Some(stats));
                }
                push_toast(
                    if has_key {
                        "Chave SteamGridDB salva localmente com segurança no backend Rust.".to_string()
                    } else {
                        "Chave SteamGridDB removida.".to_string()
                    },
                    false,
                );
            }
            Err(e) => push_toast(format!("Erro ao salvar chave: {}", e), true),
        }
    };

    let do_refresh_cache_stats = {
        let b = backend.clone();
        move |_| {
            if let Ok(stats) = b.get_cover_cache_stats() {
                cache_stats.set(Some(stats));
            }
        }
    };

    let do_open_data_folder = {
        let b = backend.clone();
        move |_| {
            let p = data_path.read().clone();
            if !p.is_empty() {
                let _ = b.open_game_folder(&p);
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
                    Ok(Ok(UpdateCheckOutcome::UpToDate { current_version, .. })) => {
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
            let _ = b.skip_update_version(&ver);
            available_update.set(None);
            push_toast(format!("Atualização {} ignorada até a próxima versão.", ver), false);
        }
    };

    let do_open_github = {
        let b = backend.clone();
        move |url: String| {
            if let Err(e) = b.open_external_url(&url) {
                push_toast(e, true);
            }
        }
    };

    let shell_cls = if *is_maximized.read() {
        "nexus-shell is-maximized"
    } else {
        "nexus-shell"
    };
    let cur_tab = *active_tab.read();
    let cur_search = search_query.read().clone();

    rsx! {
        style { "{LIQUID_GLASS_CSS}" }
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
                    disks: disks_list,
                    on_refresh_disks: do_refresh_disks,
                    refreshing_disks: *refreshing_disks.read(),
                    total_games: games_list.len(),
                    installed_count,
                    favorites_count,
                    running_games_count: running_games.len(),
                    active_game_title: running_games.first().map(|g| g.title.clone()),
                }

                div { class: "nexus-main",
                    TopBar {
                        search_query: cur_search.clone(),
                        on_search_change: move |q: String| {
                            let non_empty = !q.trim().is_empty();
                            search_query.set(q);
                            if non_empty && *active_tab.read() == NavTab::Settings {
                                active_tab.set(NavTab::Library);
                            }
                        },
                        theme_mode: current_settings.interface.theme_mode.clone(),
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
                            let w = dioxus::desktop::window();
                            let next = !w.is_maximized();
                            w.set_maximized(next);
                            is_maximized.set(next);
                        },
                        on_close_window: move |_| {
                            let min_to_tray = settings.read().minimize_to_tray;
                            let w = dioxus::desktop::window();
                            if min_to_tray {
                                w.set_visible(false);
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
                                    games: filtered_home_games,
                                    on_play_game: do_play_game.clone(),
                                    on_select_game: move |g: Game| selected_game_id.set(Some(g.id)),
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
                                    games: games_list.clone(),
                                    search_query: cur_search.clone(),
                                    on_play_game: do_play_game.clone(),
                                    on_select_game: move |g: Game| selected_game_id.set(Some(g.id)),
                                    on_toggle_favorite: do_toggle_fav.clone(),
                                }
                            },
                            NavTab::Installed => rsx! {
                                InstalledView {
                                    games: games_list.clone(),
                                    global_search: cur_search.clone(),
                                    on_play_game: do_play_game.clone(),
                                    on_select_game: move |g: Game| selected_game_id.set(Some(g.id)),
                                    on_toggle_favorite: do_toggle_fav.clone(),
                                    on_open_folder: do_open_folder.clone(),
                                    on_remove_game: do_remove_game.clone(),
                                }
                            },
                            NavTab::Favorites => rsx! {
                                FavoritesView {
                                    games: games_list.clone(),
                                    search_query: cur_search.clone(),
                                    on_play_game: do_play_game.clone(),
                                    on_select_game: move |g: Game| selected_game_id.set(Some(g.id)),
                                    on_toggle_favorite: do_toggle_fav.clone(),
                                    on_go_to_library: move |_| active_tab.set(NavTab::Library),
                                }
                            },
                            NavTab::Settings => rsx! {
                                SettingsView {
                                    settings: current_settings.clone(),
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
                                    games: games_list.clone(),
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
                    "aria-live": "polite",
                    span { "{t.message}" }
                }
            }
        }
    }
}
