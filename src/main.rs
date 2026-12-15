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
use dioxus::core::VirtualDom;
use dioxus_desktop::tao::dpi::LogicalSize;
use dioxus_desktop::tao::window::Icon as TaoIcon;
use dioxus_desktop::trayicon::menu::{Menu, MenuEvent, MenuItem};
use dioxus_desktop::trayicon::{
    Icon as TrayIconImg, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent,
};
use dioxus_desktop::wry::http::{header, Request, Response, StatusCode};
use dioxus_desktop::{Config, RequestAsyncResponder, WindowBuilder};
use events::{AppEvent, EventBus};
use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, UNIX_EPOCH};
use ui::app::NexusApp;

const APP_ICON_WIN_PNG: &[u8] = include_bytes!("../assets/icons/128x128.png");
const APP_ICON_TRAY_PNG: &[u8] = include_bytes!("../assets/icons/32x32.png");
const LIQUID_GLASS_CSS_STR: &str = include_str!("../assets/styles/liquid-glass.css");
const FONT_SORA_LATIN: &[u8] = include_bytes!("../assets/fonts/sora-latin-wght-normal.woff2");
const FONT_SORA_EXT: &[u8] = include_bytes!("../assets/fonts/sora-latin-ext-wght-normal.woff2");
const FONT_FIGTREE_LATIN: &[u8] = include_bytes!("../assets/fonts/figtree-latin-wght-normal.woff2");
const FONT_FIGTREE_EXT: &[u8] =
    include_bytes!("../assets/fonts/figtree-latin-ext-wght-normal.woff2");

/// Strict 6 MB in-memory LRU ceiling for served image assets (keeps Rust RSS lean while caching cards/thumbs).
const ASSET_CACHE_MAX_BYTES: usize = 6 * 1024 * 1024;
const ASSET_CACHE_MAX_ENTRY_BYTES: usize = 1024 * 1024;

struct CachedAsset {
    mime: &'static str,
    etag: String,
    bytes: Arc<Vec<u8>>,
}

#[derive(Default)]
struct AssetMemoryCache {
    map: HashMap<String, CachedAsset>,
    order: VecDeque<String>,
    total_bytes: usize,
}

impl AssetMemoryCache {
    fn get(&mut self, key: &str) -> Option<(&'static str, String, Arc<Vec<u8>>)> {
        if let Some(entry) = self.map.get(key) {
            let result = (entry.mime, entry.etag.clone(), Arc::clone(&entry.bytes));
            if let Some(pos) = self.order.iter().position(|k| k == key) {
                self.order.remove(pos);
                self.order.push_back(key.to_string());
            }
            Some(result)
        } else {
            None
        }
    }

    fn insert(&mut self, key: String, mime: &'static str, etag: String, bytes: Arc<Vec<u8>>) {
        let len = bytes.len();
        if len > ASSET_CACHE_MAX_ENTRY_BYTES {
            return;
        }
        if let Some(prev) = self.map.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(prev.bytes.len());
            if let Some(pos) = self.order.iter().position(|k| k == &key) {
                self.order.remove(pos);
            }
        }
        while self.total_bytes + len > ASSET_CACHE_MAX_BYTES {
            if let Some(oldest_key) = self.order.pop_front() {
                if let Some(evicted) = self.map.remove(&oldest_key) {
                    self.total_bytes = self.total_bytes.saturating_sub(evicted.bytes.len());
                }
            } else {
                break;
            }
        }
        self.total_bytes += len;
        self.order.push_back(key.clone());
        self.map.insert(key, CachedAsset { mime, etag, bytes });
    }

    fn clear(&mut self) {
        self.map.clear();
        self.map.shrink_to_fit();
        self.order.clear();
        self.order.shrink_to_fit();
        self.total_bytes = 0;
    }
}

fn asset_cache() -> &'static Mutex<AssetMemoryCache> {
    static CACHE: OnceLock<Mutex<AssetMemoryCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(AssetMemoryCache::default()))
}

/// Clear the in-memory asset LRU cache (e.g., on cover changes or tray economy mode).
pub fn clear_runtime_asset_cache() {
    if let Ok(mut cache) = asset_cache().lock() {
        cache.clear();
    }
}

/// Ask Windows to trim unused pages from this process working set (e.g., when hidden to System Tray).
pub fn trim_process_working_set() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

fn decode_png_rgba(png_bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(png_bytes).ok()?.into_rgba8();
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

fn build_static_response(
    content_type: &'static str,
    body: &'static [u8],
) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
        .body(Cow::Borrowed(body))
        .unwrap()
}

fn build_not_found() -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(Cow::Borrowed(&b"Not Found"[..]))
        .unwrap()
}

fn handle_nexus_asset_protocol_async(req: Request<Vec<u8>>, responder: RequestAsyncResponder) {
    let uri = req.uri();
    let path = uri.path();

    // 1. Embedded offline variable fonts (instant, zero disk I/O, immutable)
    match path {
        "/fonts/sora-latin-wght-normal.woff2" => {
            responder.respond(build_static_response("font/woff2", FONT_SORA_LATIN));
            return;
        }
        "/fonts/sora-latin-ext-wght-normal.woff2" => {
            responder.respond(build_static_response("font/woff2", FONT_SORA_EXT));
            return;
        }
        "/fonts/figtree-latin-wght-normal.woff2" => {
            responder.respond(build_static_response("font/woff2", FONT_FIGTREE_LATIN));
            return;
        }
        "/fonts/figtree-latin-ext-wght-normal.woff2" => {
            responder.respond(build_static_response("font/woff2", FONT_FIGTREE_EXT));
            return;
        }
        _ => {}
    }

    // 2. Local cover/hero/header/card/thumb files served with synchronous LRU fast path + async disk fallback
    if path == "/file" {
        let mut raw_file_path: Option<String> = None;
        let mut version_param = String::new();
        let mut tier = covers::ImageTier::Full;
        if let Some(query) = uri.query() {
            for pair in query.split('&') {
                if let Some(encoded) = pair.strip_prefix("p=") {
                    if let Ok(decoded) = urlencoding::decode(encoded) {
                        raw_file_path = Some(decoded.into_owned());
                    }
                } else if let Some(encoded_v) = pair.strip_prefix("v=") {
                    version_param = encoded_v.to_string();
                } else if pair == "t=thumb" {
                    tier = covers::ImageTier::Thumb;
                } else if pair == "t=card" {
                    tier = covers::ImageTier::Card;
                }
            }
        }

        let Some(decoded_path) = raw_file_path else {
            responder.respond(build_not_found());
            return;
        };

        let if_none_match = req
            .headers()
            .get(header::IF_NONE_MATCH)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        let variant_tag = tier.tag();
        let cache_key = format!("{}|{}|{}", variant_tag, decoded_path, version_param);

        // Fast synchronous LRU cache hit: zero spawn_blocking hop and zero filesystem stat()
        if let Ok(mut cache) = asset_cache().lock() {
            if let Some((cached_mime, cached_etag, cached_bytes)) = cache.get(&cache_key) {
                drop(cache);
                if if_none_match.as_deref() == Some(cached_etag.as_str()) {
                    responder.respond(
                        Response::builder()
                            .status(StatusCode::NOT_MODIFIED)
                            .header(header::ETAG, cached_etag)
                            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                            .header(header::CACHE_CONTROL, "private, max-age=86400")
                            .body(Cow::Borrowed(&b""[..]))
                            .unwrap(),
                    );
                } else {
                    responder.respond(
                        Response::builder()
                            .status(StatusCode::OK)
                            .header(header::CONTENT_TYPE, cached_mime)
                            .header(header::ETAG, cached_etag)
                            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                            .header(header::CACHE_CONTROL, "private, max-age=86400")
                            .body(Cow::Owned((*cached_bytes).clone()))
                            .unwrap(),
                    );
                }
                return;
            }
        }

        tokio::task::spawn_blocking(move || {
            let file_path = Path::new(&decoded_path);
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
            let Some(content_type) = mime else {
                responder.respond(build_not_found());
                return;
            };

            let Ok(meta) = std::fs::metadata(file_path) else {
                responder.respond(build_not_found());
                return;
            };
            let file_len = meta.len();
            if file_len == 0 || file_len > 20 * 1024 * 1024 {
                responder.respond(build_not_found());
                return;
            }
            let mtime_secs = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);

            let etag = format!("\"{}-{}-{}\"", variant_tag, file_len, mtime_secs);

            if if_none_match.as_deref() == Some(etag.as_str()) {
                responder.respond(
                    Response::builder()
                        .status(StatusCode::NOT_MODIFIED)
                        .header(header::ETAG, etag)
                        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                        .header(header::CACHE_CONTROL, "private, max-age=86400")
                        .body(Cow::Borrowed(&b""[..]))
                        .unwrap(),
                );
                return;
            }

            let loaded = match tier {
                covers::ImageTier::Card | covers::ImageTier::Thumb => {
                    covers::load_or_build_resized_variant(file_path, file_len, mtime_secs, tier)
                        .or_else(|| std::fs::read(file_path).ok().map(|b| (content_type, b)))
                }
                covers::ImageTier::Full => std::fs::read(file_path).ok().map(|b| (content_type, b)),
            };

            let Some((final_mime, bytes)) = loaded else {
                responder.respond(build_not_found());
                return;
            };

            if bytes.len() <= ASSET_CACHE_MAX_ENTRY_BYTES {
                if let Ok(mut cache) = asset_cache().lock() {
                    cache.insert(
                        cache_key,
                        final_mime,
                        etag.clone(),
                        Arc::new(bytes.clone()),
                    );
                }
            }

            responder.respond(
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, final_mime)
                    .header(header::ETAG, etag)
                    .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                    .header(header::CACHE_CONTROL, "private, max-age=86400")
                    .body(Cow::Owned(bytes))
                    .unwrap(),
            );
        });
        return;
    }

    responder.respond(build_not_found());
}

fn setup_system_tray(
    events: EventBus,
    icon_rgba: Option<(Vec<u8>, u32, u32)>,
) -> Option<dioxus_desktop::trayicon::TrayIcon> {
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
        "open" => {
            focus_existing_window();
            ev_menu.emit(AppEvent::TrayRestoreWindow);
        }
        "scan" => {
            focus_existing_window();
            ev_menu.emit(AppEvent::TrayRestoreWindow);
            ev_menu.emit(AppEvent::TrayRequestScan);
        }
        "quit" => {
            std::process::exit(0);
        }
        _ => {}
    }));

    let ev_tray = events.clone();
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            focus_existing_window();
            ev_tray.emit(AppEvent::TrayRestoreWindow);
        }
    }));

    Some(tray)
}

fn main() {
    let _instance_guard = match acquire_single_instance_or_focus() {
        Some(h) => h,
        None => return,
    };

    // Fast non-blocking startup: read cached library.json immediately (< 1ms) and open window first!
    let initial_data = storage::load_data();
    let should_auto_scan =
        initial_data.settings.auto_scan_on_startup || initial_data.last_scan_at.is_none();
    let auto_fetch_covers = initial_data.settings.auto_fetch_covers;

    let events = EventBus::new();
    let backend = NexusBackend::new(initial_data, events.clone());

    // Run startup local game scan & cover sync off the main thread in parallel with WebView2 initialization
    if should_auto_scan {
        let state_bg = Arc::clone(&backend.state);
        let events_bg = events.clone();
        std::thread::spawn(move || {
            let (existing_games, settings) = match state_bg.lock() {
                Ok(g) => (g.games.clone(), g.settings.clone()),
                Err(_) => return,
            };
            let (merged, newly_added, _, _) =
                scanner::scan_all_local_games(&existing_games, &settings);
            let scanned_at = Utc::now().to_rfc3339();
            let changed = newly_added > 0 || merged != existing_games;

            if let Ok(mut guard) = state_bg.lock() {
                let had_no_scan = guard.last_scan_at.is_none();
                guard.games = merged.clone();
                guard.last_scan_at = Some(scanned_at.clone());
                if changed || had_no_scan {
                    let _ = storage::save_data(&guard);
                }
            }

            let cover_paths: Vec<String> = merged
                .iter()
                .filter_map(|g| g.cover_path.clone())
                .collect();

            if changed {
                events_bg.emit(AppEvent::GamesScanned {
                    games: merged,
                    scanned_at,
                });
            }

            // Pre-warm missing cards/ & thumbs/ disk variants off the UI thread (instant no-op if present)
            covers::prewarm_missing_variants_for_paths(cover_paths);

            if auto_fetch_covers {
                covers::spawn_background_cover_sync(events_bg, state_bg, false);
            }
        });
    } else {
        let state_bg = Arc::clone(&backend.state);
        let events_bg = events.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(650));
            let cover_paths: Vec<String> = state_bg
                .lock()
                .map(|g| g.games.iter().filter_map(|game| game.cover_path.clone()).collect())
                .unwrap_or_default();
            covers::prewarm_missing_variants_for_paths(cover_paths);
            if auto_fetch_covers {
                covers::spawn_background_cover_sync(events_bg, state_bg, false);
            }
        });
    }

    // Start native Win32 background playtime monitor thread (counts even when games launch outside Nexus)
    tracker::spawn_background_monitor(events.clone(), Arc::clone(&backend.state));

    // Start background 24-hour GitHub Releases update checker
    updater::spawn_background_update_checker(events.clone(), Arc::clone(&backend.state));

    let tray_icon_rgba = decode_png_rgba(APP_ICON_TRAY_PNG);
    let _tray_guard = setup_system_tray(events.clone(), tray_icon_rgba);

    let mut wb = WindowBuilder::new()
        .with_title("Nexus Game Hub")
        .with_inner_size(LogicalSize::new(1340.0, 840.0))
        .with_min_inner_size(LogicalSize::new(1020.0, 660.0))
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(true)
        .with_always_on_top(false);

    if let Some((rgba, w, h)) = decode_png_rgba(APP_ICON_WIN_PNG) {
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
        .with_custom_head(format!("<style>{}</style>", LIQUID_GLASS_CSS_STR))
        .with_asynchronous_custom_protocol("nexus", |_wv_id, req, responder| {
            handle_nexus_asset_protocol_async(req, responder)
        });

    // Lean Tokio multi-thread runtime (2 worker threads instead of N logical cores)
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(8)
        .enable_all()
        .build()
        .expect("Falha ao iniciar runtime assíncrono Tokio");

    runtime.block_on(tokio::task::unconstrained(async move {
        let mut virtual_dom = VirtualDom::new(NexusApp);
        virtual_dom.insert_any_root_context(Box::new(backend));
        dioxus_desktop::launch::launch_virtual_dom_blocking(virtual_dom, cfg);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        AddManualGameInput, AppData, AppSettings, Game, GameSource, InterfaceSettings,
    };
    use std::process::Command;
    use std::time::{Duration, Instant};

    #[test]
    fn test_real_disks_detection() {
        let t0 = Instant::now();
        let detected = disks::get_system_disks();
        let dt = t0.elapsed();
        println!(
            "[TEST DISKS] Detectados {} disco(s) em {:.2} ms:",
            detected.len(),
            dt.as_secs_f64() * 1000.0
        );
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
        let c = detected
            .iter()
            .find(|d| d.letter == "C:")
            .expect("Disco C: deve estar presente");
        assert!(c.total_bytes > 10_000_000_000);
        assert!(c.free_bytes <= c.total_bytes);
        assert!(c.disk_type == "SSD" || c.disk_type == "HD");
    }

    #[test]
    fn test_local_scanner_no_fake_games() {
        let settings = AppSettings::default();
        let t0 = Instant::now();
        let (games, newly_added, _, sources) = scanner::scan_all_local_games(&[], &settings);
        let cold_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let t1 = Instant::now();
        let (warm_games, warm_new, _, _) = scanner::scan_all_local_games(&games, &settings);
        let warm_ms = t1.elapsed().as_secs_f64() * 1000.0;
        println!(
            "[TEST SCANNER] Fontes: {:?} | Encontrados: {} jogos reais ({} novos) | Cold: {:.1} ms | Warm incremental: {:.1} ms",
            sources,
            games.len(),
            newly_added,
            cold_ms,
            warm_ms
        );
        assert_eq!(warm_games.len(), games.len());
        assert_eq!(warm_new, 0);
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

        let watched = tracker::build_watched_exe_set(&app_data.games);
        let mut tracker = tracker::PlaytimeTracker::new();
        for _ in 0..4 {
            let snap = tracker::capture_running_processes_filtered(Some(&watched));
            let (payload, _) = tracker.process_tick(&mut app_data, &snap, Instant::now());
            assert!(payload.active_game_ids.contains(&manual.id));
            std::thread::sleep(Duration::from_millis(900));
        }

        let _ = direct_child.kill();
        let _ = direct_child.wait();
        std::thread::sleep(Duration::from_millis(300));

        let snap_after = tracker::capture_running_processes_filtered(Some(&watched));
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
        assert!(updater::is_newer_version("1.4.0", "1.4.1"));
        assert!(!updater::is_newer_version("1.4.0", "v1.4.0"));
        assert!(!updater::is_newer_version("1.4.0", "v1.3.0"));

        // 2. 24-hour check interval verification
        let now = Utc::now();
        assert!(updater::should_check_now(None, now));
        let twenty_hours_ago = (now - ChronoDuration::hours(20)).to_rfc3339();
        assert!(!updater::should_check_now(Some(&twenty_hours_ago), now));
        let twenty_five_hours_ago = (now - ChronoDuration::hours(25)).to_rfc3339();
        assert!(updater::should_check_now(Some(&twenty_five_hours_ago), now));

        // 3. Real GitHub Releases endpoint check
        let expected_tag = updater::normalize_version_tag(updater::CURRENT_VERSION);
        let outcome = updater::check_github_latest_release()
            .expect("Consulta à API pública do GitHub Releases deve funcionar");
        println!("[TEST UPDATER] GitHub check result: {:?}", outcome);
        match outcome {
            updater::UpdateCheckOutcome::UpToDate {
                current_version,
                latest_version,
            } => {
                assert_eq!(current_version, expected_tag);
                assert!(!latest_version.is_empty());
            }
            updater::UpdateCheckOutcome::UpdateAvailable(info) => {
                assert!(updater::is_newer_version(
                    updater::CURRENT_VERSION,
                    &info.latest_version
                ));
            }
        }

        // 4. Debug simulated update payload check (when compiled with debug-updater)
        #[cfg(feature = "debug-updater")]
        {
            let sim = updater::build_simulated_update();
            assert!(sim.is_simulated);
            assert!(updater::is_newer_version(
                &sim.current_version,
                &sim.latest_version
            ));
            assert!(!sim.changelog.is_empty());
            assert!(sim.download_url.is_some());
        }
    }

    #[test]
    fn test_large_library_500_games_filter_sort_and_prewarm_cache() {
        // 1. Verify ASCII fast path + UTF-8 fallback for contains_ignore_case
        assert!(format::contains_ignore_case("Grand Theft Auto V Enhanced", "auto v"));
        assert!(format::contains_ignore_case("Cyberpunk 2077", "cyber"));
        assert!(!format::contains_ignore_case("Fortnite", "minecraft"));
        assert!(format::contains_ignore_case("Ação e Aventura", "ação"));
        assert!(format::contains_ignore_case("Estratégia", "estratégia"));

        // 2. Scalability microbenchmark: 500 Arc<Game> items (zero deep Game clones)
        let categories = ["Ação", "RPG", "FPS", "Corrida", "Estratégia", "Indie"];
        let games: Vec<Arc<Game>> = (0..500usize)
            .map(|i| {
                Arc::new(Game {
                    id: format!("bench:game_{:04}", i),
                    title: format!("Benchmark Title {} Edition", 500 - i),
                    executable_path: format!("C:\\Games\\Game_{}\\game_{}.exe", i, i),
                    executable_name: format!("game_{}.exe", i),
                    match_executables: vec![format!("game_{}.exe", i)],
                    install_dir: format!("C:\\Games\\Game_{}", i),
                    source: if i % 2 == 0 {
                        GameSource::Steam
                    } else {
                        GameSource::Epic
                    },
                    source_id: Some(format!("{}", 10000 + i)),
                    category: categories[i % categories.len()].to_string(),
                    playtime_seconds: (i as u64) * 37,
                    last_played: Some(Utc::now().to_rfc3339()),
                    added_at: Utc::now().to_rfc3339(),
                    size_bytes: (i as u64 + 1) * 512_000_000,
                    drive_letter: Some(if i % 3 == 0 { "C:" } else { "H:" }.to_string()),
                    is_favorite: i % 10 == 0,
                    is_installed: true,
                    cover_path: None,
                    hero_path: None,
                    header_path: None,
                    cover_width: Some(1200),
                    cover_height: Some(1800),
                    cover_source: Some("Steam Store CDN".to_string()),
                    manual_cover: false,
                    icon_data_url: None,
                    launch_args: String::new(),
                    custom_title: false,
                    is_running: false,
                    current_session_seconds: 0,
                })
            })
            .collect();

        let t0 = Instant::now();
        let q = "title 4";
        let mut filtered: Vec<Arc<Game>> = games
            .iter()
            .filter(|g| {
                format::contains_ignore_case(&g.title, q)
                    || format::contains_ignore_case(&g.category, q)
                    || format::contains_ignore_case(&g.executable_name, q)
            })
            .cloned()
            .collect();
        filtered.sort_by(|a, b| {
            a.title
                .as_bytes()
                .iter()
                .map(|c| c.to_ascii_lowercase())
                .cmp(b.title.as_bytes().iter().map(|c| c.to_ascii_lowercase()))
        });
        let dt_us = t0.elapsed().as_micros();
        println!(
            "[TEST SCALE 500] Filter+Sort 500 Arc<Game> -> {} matches in {} us ({:.3} ms)",
            filtered.len(),
            dt_us,
            dt_us as f64 / 1000.0
        );
        assert!(filtered.len() > 50);

        // 3. Verify prewarm_variants_from_image generates both cards/ (520x780) & thumbs/ (160x240)
        let temp_dir =
            std::env::temp_dir().join(format!("nexus_prewarm_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        std::env::set_var("NEXUS_DATA_DIR", &temp_dir);

        let src_cover = temp_dir.join("sample_hd_cover.jpg");
        let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(1200, 1800, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 128])
        }));
        img.save(&src_cover).unwrap();

        let t_pre = Instant::now();
        covers::prewarm_variants_from_image(&src_cover, &img);
        let pre_ms = t_pre.elapsed().as_secs_f64() * 1000.0;

        let meta = std::fs::metadata(&src_cover).unwrap();
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let t_hit = Instant::now();
        let (card_mime, card_bytes) = covers::load_or_build_resized_variant(
            &src_cover,
            meta.len(),
            mtime,
            covers::ImageTier::Card,
        )
        .expect("Card variant should exist on disk");
        let (thumb_mime, thumb_bytes) = covers::load_or_build_resized_variant(
            &src_cover,
            meta.len(),
            mtime,
            covers::ImageTier::Thumb,
        )
        .expect("Thumb variant should exist on disk");
        let hit_ms = t_hit.elapsed().as_secs_f64() * 1000.0;

        println!(
            "[TEST PREWARM] 1200x1800 -> prewarm {:.1} ms | card={} B ({}) | thumb={} B ({}) | disk hit {:.2} ms",
            pre_ms,
            card_bytes.len(),
            card_mime,
            thumb_bytes.len(),
            thumb_mime,
            hit_ms
        );
        assert_eq!(card_mime, "image/jpeg");
        assert_eq!(thumb_mime, "image/jpeg");
        assert!(!card_bytes.is_empty());
        assert!(!thumb_bytes.is_empty());
        assert!(thumb_bytes.len() < card_bytes.len());

        std::env::remove_var("NEXUS_DATA_DIR");
        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
