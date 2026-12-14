//! Nexus Launcher (Nexus Game Hub) — 100% Pure Rust Windows Game Launcher (Dioxus Desktop).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub mod backend;
pub mod covers;
pub mod disks;
pub mod events;
pub mod format;
pub mod icon_extract;
pub mod launcher;
pub mod models;
pub mod scanner;
pub mod storage;
pub mod theme_engine;
pub mod tracker;
pub mod ui;
pub mod updater;

use backend::NexusBackend;
use chrono::Utc;
use dioxus::desktop::tao::dpi::LogicalSize;
use dioxus::desktop::tao::window::Icon as TaoIcon;
use dioxus::desktop::trayicon::menu::{Menu, MenuEvent, MenuItem};
use dioxus::desktop::trayicon::{
    Icon as TrayIconImg, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
};
use dioxus::desktop::wry::http::{header, Response, StatusCode};
use dioxus::desktop::{Config, WindowBuilder};
use events::{AppEvent, EventBus};
use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;
use ui::app::NexusApp;

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icons/icon.png");
const FONT_SORA_LATIN: &[u8] = include_bytes!("../assets/fonts/sora-latin-wght-normal.woff2");
const FONT_SORA_EXT: &[u8] = include_bytes!("../assets/fonts/sora-latin-ext-wght-normal.woff2");
const FONT_FIGTREE_LATIN: &[u8] = include_bytes!("../assets/fonts/figtree-latin-wght-normal.woff2");
const FONT_FIGTREE_EXT: &[u8] =
    include_bytes!("../assets/fonts/figtree-latin-ext-wght-normal.woff2");

fn decode_app_icon_rgba() -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    Some((img.into_raw(), w, h))
}

fn focus_existing_window() {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
        };
        let title: Vec<u16> = OsStr::new("Nexus Game Hub")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
        }
    }
}

fn acquire_single_instance_or_focus() -> Option<windows_sys::Win32::Foundation::HANDLE> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let mutex_name: Vec<u16> = OsStr::new("Local\\NexusGameHub_SingleInstance_v1")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            focus_existing_window();
            if !handle.is_null() {
                CloseHandle(handle);
            }
            return None;
        }
        Some(handle)
    }
}

fn handle_nexus_asset_protocol(
    req: dioxus::desktop::wry::http::Request<Vec<u8>>,
) -> Response<Cow<'static, [u8]>> {
    let uri = req.uri();
    let path = uri.path();

    // 1. Embedded offline self-hosted variable fonts (Sora + Figtree)
    match path {
        "/fonts/sora-latin-wght-normal.woff2" => {
            return Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "font/woff2")
                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
                .body(Cow::Borrowed(FONT_SORA_LATIN))
                .unwrap();
        }
        "/fonts/sora-latin-ext-wght-normal.woff2" => {
            return Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "font/woff2")
                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
                .body(Cow::Borrowed(FONT_SORA_EXT))
                .unwrap();
        }
        "/fonts/figtree-latin-wght-normal.woff2" => {
            return Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "font/woff2")
                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
                .body(Cow::Borrowed(FONT_FIGTREE_LATIN))
                .unwrap();
        }
        "/fonts/figtree-latin-ext-wght-normal.woff2" => {
            return Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "font/woff2")
                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
                .body(Cow::Borrowed(FONT_FIGTREE_EXT))
                .unwrap();
        }
        _ => {}
    }

    // 2. Local cover/hero/header image files streamed directly from Rust disk cache
    if path == "/file" {
        if let Some(query) = uri.query() {
            for pair in query.split('&') {
                if let Some(encoded) = pair.strip_prefix("p=") {
                    if let Ok(decoded) = urlencoding::decode(encoded) {
                        let file_path = Path::new(decoded.as_ref());
                        let ext = file_path
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        let mime = match ext.as_str() {
                            "png" => Some("image/png"),
                            "jpg" | "jpeg" => Some("image/jpeg"),
                            "webp" => Some("image/webp"),
                            "bmp" => Some("image/bmp"),
                            "ico" => Some("image/x-icon"),
                            _ => None,
                        };
                        if let Some(content_type) = mime {
                            if let Ok(bytes) = std::fs::read(file_path) {
                                if bytes.len() <= 20 * 1024 * 1024 {
                                    return Response::builder()
                                        .status(StatusCode::OK)
                                        .header(header::CONTENT_TYPE, content_type)
                                        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                                        .header(header::CACHE_CONTROL, "private, max-age=3600")
                                        .body(Cow::Owned(bytes))
                                        .unwrap();
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(Cow::Borrowed(&b"Not Found"[..]))
        .unwrap()
}

fn setup_system_tray(events: EventBus, icon_rgba: Option<(Vec<u8>, u32, u32)>) -> Option<dioxus::desktop::trayicon::TrayIcon> {
    let menu = Menu::new();
    let open_item = MenuItem::with_id("open", "Abrir Nexus Game Hub", true, None);
    let scan_item = MenuItem::with_id("scan", "Escanear Jogos Locais", true, None);
    let quit_item = MenuItem::with_id("quit", "Sair do Nexus", true, None);
    let _ = menu.append_items(&[&open_item, &scan_item, &quit_item]);

    let mut builder = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Nexus Game Hub — Monitorando tempo de jogo")
        .with_menu_on_left_click(false);

    if let Some((rgba, w, h)) = icon_rgba {
        if let Ok(icon) = TrayIconImg::from_rgba(rgba, w, h) {
            builder = builder.with_icon(icon);
        }
    }

    let tray = builder.build().ok()?;

    let ev_menu = events.clone();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| match event.id.as_ref() {
        "open" => focus_existing_window(),
        "scan" => {
            focus_existing_window();
            ev_menu.emit(AppEvent::TrayRequestScan);
        }
        "quit" => {
            std::process::exit(0);
        }
        _ => {}
    }));

    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            focus_existing_window();
        }
    }));

    Some(tray)
}

fn main() {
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
    let events = EventBus::new();
    let backend = NexusBackend::new(initial_data, events.clone());

    // Start native Rust background playtime monitor thread (counts even when games launch outside Nexus)
    tracker::spawn_background_monitor(events.clone(), Arc::clone(&backend.state));

    // Start non-blocking background HD cover fetcher
    if auto_fetch_covers {
        covers::spawn_background_cover_sync(events.clone(), Arc::clone(&backend.state), false);
    }

    // Start background 24-hour GitHub Releases update checker
    updater::spawn_background_update_checker(events.clone(), Arc::clone(&backend.state));

    let icon_rgba = decode_app_icon_rgba();
    let _tray_guard = setup_system_tray(events.clone(), icon_rgba.clone());

    let mut wb = WindowBuilder::new()
        .with_title("Nexus Game Hub")
        .with_inner_size(LogicalSize::new(1340.0, 840.0))
        .with_min_inner_size(LogicalSize::new(1020.0, 660.0))
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(true)
        .with_always_on_top(false);

    if let Some((rgba, w, h)) = icon_rgba {
        if let Ok(win_icon) = TaoIcon::from_rgba(rgba, w, h) {
            wb = wb.with_window_icon(Some(win_icon));
        }
    }

    // Put WebView2 data inside Nexus local data dir so portable .exe runs from anywhere cleanly
    let webview_data_dir = storage::resolve_data_dir().join("webview2");
    let _ = std::fs::create_dir_all(&webview_data_dir);

    let cfg = Config::new()
        .with_window(wb)
        .with_data_directory(webview_data_dir)
        .with_background_color((5, 14, 28, 0))
        .with_disable_context_menu(true)
        .with_custom_protocol("nexus", |_wv_id, req| handle_nexus_asset_protocol(req));

    dioxus::LaunchBuilder::desktop()
        .with_cfg(cfg)
        .with_context(backend)
        .launch(NexusApp);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AddManualGameInput, AppData, AppSettings, Game, GameSource, InterfaceSettings};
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
        let c = detected.iter().find(|d| d.letter == "C:").expect("Disco C: deve estar presente");
        assert!(c.total_bytes > 10_000_000_000);
        assert!(c.free_bytes <= c.total_bytes);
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
    fn test_interface_customization_persistence_and_rust_theme_engine() {
        let temp_dir =
            std::env::temp_dir().join(format!("nexus_rust_ui_test_{}", uuid::Uuid::new_v4()));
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
            cover_aspect: "3:4".to_string(),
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

        // Verify pure-Rust theme engine generates exact CSS variables & Win32 auto theme
        let eff = theme_engine::resolve_effective_theme("auto");
        assert!(eff == "dark" || eff == "light");
        let css = theme_engine::build_dynamic_theme_css(&reloaded.settings.interface, eff);
        assert!(css.contains("--accent-primary: #0891b2;"));
        assert!(css.contains("--glass-blur: 24px;"));
        assert!(css.contains("--radius-card: 18px;"));
        assert!(css.contains("--library-card-min: 210px;"));
        assert!(css.contains("--cover-aspect-ratio: 3 / 4;"));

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

        std::env::remove_var("NEXUS_DATA_DIR");
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_cover_online_fetch_quality_cache_fallback_and_manual_override() {
        let temp_dir =
            std::env::temp_dir().join(format!("nexus_rust_covers_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        std::env::set_var("NEXUS_DATA_DIR", &temp_dir);

        assert!(covers::title_match_score("Fortnite", "Fortnite") >= 0.99);
        assert_eq!(
            covers::title_match_score("Fortnite", "Fortnite - Frozen Legends Pack"),
            0.0
        );
        assert!(covers::validate_portrait_image(b"not an image").is_err());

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

        for (id, title, src) in [
            ("local:fortnite", "Fortnite", GameSource::LocalFolder),
            ("local:deathloop", "DEATHLOOP", GameSource::LocalFolder),
            ("rockstar:gtav", "GTAV Enhanced", GameSource::Rockstar),
            ("xbox:minecraft", "Minecraft Launcher", GameSource::Xbox),
        ] {
            let game = make_game(id, title, src);
            let res = covers::resolve_cover_for_game(&game, None, false)
                .expect("Consulta online não deve falhar")
                .unwrap_or_else(|| panic!("Deveria encontrar capa oficial para {}", title));
            let w = res.cover_width.unwrap_or(0);
            let h = res.cover_height.unwrap_or(0);
            println!("[TEST COVER] {} -> {}x{} ({})", title, w, h, res.source);
            assert!(w >= 600 && h >= 900);
            let cached = covers::resolve_cover_for_game(&game, None, false)
                .unwrap()
                .unwrap();
            assert!(cached.from_cache);
        }

        let unknown = make_game(
            "manual:nonexistent_xyz",
            "XyZ_JogoInexistente_Teste_99481",
            GameSource::Manual,
        );
        assert!(covers::resolve_cover_for_game(&unknown, None, false)
            .unwrap()
            .is_none());

        let manual_img_path = temp_dir.join("custom_poster.png");
        image::RgbaImage::new(600, 900)
            .save(&manual_img_path)
            .unwrap();
        let (stored_path, mw, mh) =
            covers::store_manual_cover("local:fortnite", &manual_img_path.to_string_lossy())
                .unwrap();
        assert_eq!((mw, mh), (600, 900));
        assert!(Path::new(&stored_path).exists());

        std::env::remove_var("NEXUS_DATA_DIR");
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_manual_add_launch_and_direct_playtime_tracking() {
        let temp_dir =
            std::env::temp_dir().join(format!("nexus_rust_play_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        std::env::set_var("NEXUS_DATA_DIR", &temp_dir);

        let test_exe = temp_dir.join("nexus_test_game_sim.exe");
        std::fs::copy(r"C:\Windows\System32\PING.EXE", &test_exe).unwrap();

        let manual = launcher::create_manual_game(AddManualGameInput {
            title: "Nexus Pure Rust Test Game".to_string(),
            executable_path: test_exe.to_string_lossy().to_string(),
            category: Some("Ação".to_string()),
            cover_path: None,
            launch_args: Some("127.0.0.1 -n 5".to_string()),
        })
        .expect("Deve criar jogo manual válido");

        let mut app_data = AppData::default();
        app_data.games.push(manual.clone());
        storage::save_data(&app_data).unwrap();

        let pid = launcher::launch_game_process(&manual).unwrap();
        assert!(pid > 0);
        std::thread::sleep(Duration::from_millis(400));
        let _ = Command::new("taskkill")
            .args(["/F", "/PID", &pid.to_string()])
            .output();
        std::thread::sleep(Duration::from_millis(300));

        let mut direct_child = Command::new(&test_exe)
            .args(["127.0.0.1", "-n", "6"])
            .spawn()
            .unwrap();

        let mut sys = System::new();
        let mut tracker = tracker::PlaytimeTracker::new();
        for _ in 0..4 {
            let snap = tracker::capture_running_processes(&mut sys);
            let (payload, _) = tracker.process_tick(&mut app_data, &snap, Instant::now());
            assert!(payload.active_game_ids.contains(&manual.id));
            std::thread::sleep(Duration::from_millis(900));
        }

        let _ = direct_child.kill();
        let _ = direct_child.wait();
        std::thread::sleep(Duration::from_millis(300));

        let snap_after = tracker::capture_running_processes(&mut sys);
        let (payload_after, persisted) =
            tracker.process_tick(&mut app_data, &snap_after, Instant::now());
        assert!(!payload_after.active_game_ids.contains(&manual.id));
        assert!(persisted);

        let reloaded = storage::load_data();
        let saved_game = reloaded.games.iter().find(|g| g.id == manual.id).unwrap();
        assert!(saved_game.playtime_seconds >= 2);
        assert!(saved_game.last_played.is_some());

        std::env::remove_var("NEXUS_DATA_DIR");
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_updater_semver_24h_interval_and_github_check() {
        use chrono::Duration as ChronoDuration;

        // 1. SemVer parsing & comparison
        assert_eq!(updater::parse_semver("v1.3.0"), Some((1, 3, 0)));
        assert_eq!(updater::parse_semver("1.4"), Some((1, 4, 0)));
        assert_eq!(updater::parse_semver("v2.0.1-beta.1"), Some((2, 0, 1)));
        assert!(updater::is_newer_version("1.3.0", "v1.4.0"));
        assert!(updater::is_newer_version("1.3.0", "1.3.1"));
        assert!(!updater::is_newer_version("1.3.0", "v1.3.0"));
        assert!(!updater::is_newer_version("1.3.0", "v1.2.0"));

        // 2. 24-hour check interval verification
        let now = Utc::now();
        assert!(updater::should_check_now(None, now));
        let twenty_hours_ago = (now - ChronoDuration::hours(20)).to_rfc3339();
        assert!(!updater::should_check_now(Some(&twenty_hours_ago), now));
        let twenty_five_hours_ago = (now - ChronoDuration::hours(25)).to_rfc3339();
        assert!(updater::should_check_now(Some(&twenty_five_hours_ago), now));

        // 3. Real GitHub Releases endpoint check (current 1.3.0 >= latest 1.2.0 -> UpToDate)
        let outcome = updater::check_github_latest_release()
            .expect("Consulta à API pública do GitHub Releases deve funcionar");
        println!("[TEST UPDATER] GitHub check result: {:?}", outcome);
        match outcome {
            updater::UpdateCheckOutcome::UpToDate { current_version, latest_version } => {
                assert_eq!(current_version, "v1.3.0");
                assert!(!latest_version.is_empty());
            }
            updater::UpdateCheckOutcome::UpdateAvailable(info) => {
                assert!(updater::is_newer_version("1.3.0", &info.latest_version));
            }
        }

        // 4. Debug simulated update payload check (when compiled with debug-updater)
        #[cfg(feature = "debug-updater")]
        {
            let sim = updater::build_simulated_update();
            assert!(sim.is_simulated);
            assert!(updater::is_newer_version(&sim.current_version, &sim.latest_version));
            assert!(!sim.changelog.is_empty());
            assert!(sim.download_url.is_some());
        }
    }
}
