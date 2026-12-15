use crate::disks::get_system_disks;
use crate::icon_extract::{extract_exe_icon_data_url, inspect_image_dimensions};
use crate::models::{AppSettings, DiskInfo, Game, GameSource};
use chrono::Utc;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER,
    HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ,
};

struct ExistingLookup<'a> {
    by_id: HashMap<&'a str, &'a Game>,
    by_dir: HashMap<String, &'a Game>,
}

impl<'a> ExistingLookup<'a> {
    fn new(existing: &'a [Game]) -> Self {
        let mut by_id = HashMap::with_capacity(existing.len());
        let mut by_dir = HashMap::with_capacity(existing.len());
        for g in existing {
            by_id.insert(g.id.as_str(), g);
            if !g.install_dir.is_empty() {
                by_dir.insert(g.install_dir.to_ascii_lowercase(), g);
            }
        }
        Self { by_id, by_dir }
    }

    fn find(&self, id: &str, install_dir_norm: &str) -> Option<&'a Game> {
        self.by_id
            .get(id)
            .copied()
            .or_else(|| self.by_dir.get(&install_dir_norm.to_ascii_lowercase()).copied())
    }

    fn resolve_executables(
        &self,
        id: &str,
        dir: &Path,
        install_dir_norm: &str,
        title_hint: &str,
    ) -> (Option<PathBuf>, Vec<String>) {
        if let Some(prev) = self.find(id, install_dir_norm) {
            if !prev.executable_path.is_empty() && Path::new(&prev.executable_path).exists() {
                return (
                    Some(PathBuf::from(&prev.executable_path)),
                    prev.match_executables.clone(),
                );
            }
        }
        discover_game_executables(dir, title_hint)
    }

    fn resolve_dir_size(&self, id: &str, dir: &Path, install_dir_norm: &str) -> u64 {
        if let Some(prev) = self.find(id, install_dir_norm) {
            if prev.size_bytes > 0 {
                return prev.size_bytes;
            }
        }
        compute_dir_size_bytes(dir)
    }

    fn resolve_icon(
        &self,
        id: &str,
        install_dir_norm: &str,
        exe_path: &str,
        has_local_cover: bool,
    ) -> Option<String> {
        if let Some(prev) = self.find(id, install_dir_norm) {
            if prev.icon_data_url.is_some() {
                return prev.icon_data_url.clone();
            }
            if prev.cover_path.is_some() {
                return None;
            }
        }
        if has_local_cover {
            None
        } else {
            extract_exe_icon_data_url(exe_path)
        }
    }
}

const BLACKLISTED_EXE_TOKENS: &[&str] = &[
    "unins",
    "uninstall",
    "setup",
    "install",
    "redist",
    "vcredist",
    "vc_redist",
    "dxsetup",
    "directx",
    "dotnet",
    "crash",
    "crashpad",
    "bugreport",
    "reporter",
    "quicksfv",
    "sfv",
    "md5",
    "checksum",
    "beservice",
    "battleye",
    "easyanticheat_setup",
    "easyanticheat_eos_setup",
    "anticheat",
    "ueprereq",
    "prereq",
    "webview2",
    "cefprocess",
    "epicwebhelper",
    "social-club",
    "rockstar-games-launcher",
    "rockstar-games-epic",
    "updater",
    "update.exe",
    "autoupdate",
    "helper",
    "eac_launcher",
    "register",
    "configurator",
    "benchmark_setup",
    "activation",
    "cleanup",
    "repair",
    "7za",
    "7z",
    "zip",
    "aria2",
    "curl",
    "python",
    "node.exe",
];

// Known non-game Steam AppIDs (redistributables, runtimes, soundtracks/tools)
const ALWAYS_SKIP_STEAM_IDS: &[&str] = &[
    "228980",  // Steamworks Common Redistributables
    "1070560", // Steam Linux Runtime
    "1391110", // Steam Linux Runtime - Soldier
    "1628350", // Steam Linux Runtime - Sniper
    "1493710", // Proton Experimental
    "1887720", // Proton 7
    "2348590", // Proton 8
    "2805730", // Proton 9
];

const STEAM_TOOL_APP_IDS: &[&str] = &[
    "365670", // Blender
    "404790", // Godot Engine
    "431960", // Wallpaper Engine
    "250820", // SteamVR
    "388080", // Borderless Gaming
    "993090", // Lossless Scaling
    "223850", // 3DMark
    "1007",   // Steam Client Bootstrapper
];

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn read_reg_string(root: HKEY, subkey: &str, value_name: &str) -> Option<String> {
    let wide_subkey = to_wide_null(subkey);
    let wide_val = to_wide_null(value_name);
    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(root, wide_subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let mut data_type: u32 = 0;
        let mut buf_size: u32 = 0;
        let status = RegQueryValueExW(
            hkey,
            wide_val.as_ptr(),
            std::ptr::null_mut(),
            &mut data_type,
            std::ptr::null_mut(),
            &mut buf_size,
        );
        if status != 0 || data_type != REG_SZ || buf_size < 2 {
            RegCloseKey(hkey);
            return None;
        }

        let mut buf = vec![0u16; (buf_size as usize / 2) + 1];
        let status2 = RegQueryValueExW(
            hkey,
            wide_val.as_ptr(),
            std::ptr::null_mut(),
            &mut data_type,
            buf.as_mut_ptr() as *mut u8,
            &mut buf_size,
        );
        RegCloseKey(hkey);
        if status2 != 0 {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    }
}

fn enum_reg_subkeys(root: HKEY, subkey: &str) -> Vec<String> {
    let wide_subkey = to_wide_null(subkey);
    let mut keys = Vec::new();
    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(root, wide_subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return keys;
        }
        let mut index: u32 = 0;
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let status = RegEnumKeyExW(
                hkey,
                index,
                name_buf.as_mut_ptr(),
                &mut name_len,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            if status != 0 {
                break;
            }
            keys.push(String::from_utf16_lossy(&name_buf[..name_len as usize]));
            index += 1;
        }
        RegCloseKey(hkey);
    }
    keys
}

pub fn normalize_path(path: &Path) -> String {
    let s = path.to_string_lossy().replace('/', "\\");
    s.trim_end_matches('\\').to_string()
}

pub fn extract_drive_letter(path_str: &str) -> Option<String> {
    let bytes = path_str.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        Some(format!("{}:", (bytes[0] as char).to_ascii_uppercase()))
    } else {
        None
    }
}

pub fn is_blacklisted_exe(path: &Path) -> bool {
    let file_name = match path.file_name().and_then(|n| n.to_str()) {
        Some(n) => n.to_ascii_lowercase(),
        None => return true,
    };
    if !file_name.ends_with(".exe") {
        return true;
    }

    let path_lower = path.to_string_lossy().to_ascii_lowercase();
    if path_lower.contains("\\_commonredist\\")
        || path_lower.contains("\\redist\\")
        || path_lower.contains("\\redistributables\\")
        || path_lower.contains("\\__installer\\")
        || path_lower.contains("\\directx\\")
        || path_lower.contains("\\vcredist\\")
        || path_lower.contains("\\battleye\\")
        || path_lower.contains("\\easyanticheat\\")
        || path_lower.contains("\\crashreport")
    {
        return true;
    }

    BLACKLISTED_EXE_TOKENS
        .iter()
        .any(|token| file_name.contains(token))
}

fn tokenize_name(s: &str) -> Vec<String> {
    s.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|tok| tok.len() >= 2)
        .map(|tok| tok.to_string())
        .collect()
}

/// Find the best primary executable and all valid candidate executable names inside a game folder.
pub fn discover_game_executables(dir: &Path, title_hint: &str) -> (Option<PathBuf>, Vec<String>) {
    if !dir.exists() || !dir.is_dir() {
        return (None, Vec::new());
    }

    let title_tokens = tokenize_name(title_hint);
    let mut candidates: Vec<(i64, u64, PathBuf)> = Vec::new();
    let mut all_valid_names: HashSet<String> = HashSet::new();

    for entry in WalkDir::new(dir)
        .max_depth(4)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if is_blacklisted_exe(path) {
            continue;
        }

        let file_name = match path.file_name().and_then(|n| n.to_str()) {
            Some(n) => n.to_ascii_lowercase(),
            None => continue,
        };
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        // Skip tiny stub binaries (< 32 KB) unless nothing else exists
        let mut score: i64 = 0;

        if entry.depth() == 1 {
            score += 40;
        } else if entry.depth() == 2 {
            score += 20;
        }

        // Unreal Engine shipping binaries are almost always the actual game executable
        if stem.ends_with("-win64-shipping") || stem.ends_with("-shipping") {
            score += 85;
        }

        // Token match against game title
        for tok in &title_tokens {
            if stem.contains(tok) {
                score += 45;
            }
        }

        // Slight penalty for generic "launcher" when real game exe also exists
        if stem.contains("launcher") && !title_hint.to_ascii_lowercase().contains("launcher") {
            score -= 15;
        }

        // Larger binaries are more likely to be the game engine executable
        if size > 5 * 1024 * 1024 {
            score += 30;
        } else if size > 512 * 1024 {
            score += 15;
        } else if size < 32 * 1024 {
            score -= 25;
        }

        all_valid_names.insert(file_name);
        candidates.push((score, size, path.to_path_buf()));
    }

    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    let best = candidates.first().map(|(_, _, p)| p.clone());
    let mut names: Vec<String> = all_valid_names.into_iter().collect();
    names.sort();
    (best, names)
}

pub fn compute_dir_size_bytes(dir: &Path) -> u64 {
    if !dir.exists() {
        return 0;
    }
    let mut total: u64 = 0;
    for entry in WalkDir::new(dir)
        .max_depth(8)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

fn infer_category(title: &str) -> String {
    let lower = title.to_ascii_lowercase();
    if lower.contains("forza")
        || lower.contains("nfs")
        || lower.contains("need for speed")
        || lower.contains("rally")
        || lower.contains("f1 ")
        || lower.contains("racing")
        || lower.contains("assetto")
    {
        "Corrida".to_string()
    } else if lower.contains("fifa")
        || lower.contains("fc 2")
        || lower.contains("rematch")
        || lower.contains("nba")
        || lower.contains("rocket league")
        || lower.contains("football")
    {
        "Esportes".to_string()
    } else if lower.contains("bodycam")
        || lower.contains("counter-strike")
        || lower.contains("valorant")
        || lower.contains("call of duty")
        || lower.contains("deathloop")
        || lower.contains("warframe")
        || lower.contains("doom")
        || lower.contains("apex")
        || lower.contains("fortnite")
        || lower.contains("battlefield")
    {
        "Ação".to_string()
    } else if lower.contains("elden")
        || lower.contains("cyberpunk")
        || lower.contains("baldur")
        || lower.contains("witcher")
        || lower.contains("skyrim")
        || lower.contains("hogwarts")
        || lower.contains("diablo")
        || lower.contains("fallout")
        || lower.contains("persona")
    {
        "RPG".to_string()
    } else if lower.contains("minecraft")
        || lower.contains("playground")
        || lower.contains("simulator")
        || lower.contains("sim ")
        || lower.contains("tycoon")
        || lower.contains("terraria")
        || lower.contains("stardew")
    {
        "Simulação".to_string()
    } else if lower.contains("gta")
        || lower.contains("grand theft auto")
        || lower.contains("red dead")
        || lower.contains("spider-man")
        || lower.contains("god of war")
        || lower.contains("ghost of")
        || lower.contains("last of us")
        || lower.contains("subnautica")
    {
        "Aventura".to_string()
    } else if lower.contains("scam")
        || lower.contains("among us")
        || lower.contains("lethal")
        || lower.contains("friends")
        || lower.contains("party")
    {
        "Multiplayer".to_string()
    } else {
        "Ação".to_string()
    }
}

fn find_steam_root() -> Option<PathBuf> {
    if let Some(p) = read_reg_string(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath") {
        let pb = PathBuf::from(p.replace('/', "\\"));
        if pb.exists() {
            return Some(pb);
        }
    }
    if let Some(p) = read_reg_string(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\WOW6432Node\Valve\Steam",
        "InstallPath",
    ) {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return Some(pb);
        }
    }
    for candidate in &[
        r"C:\Program Files (x86)\Steam",
        r"C:\Program Files\Steam",
        r"D:\Steam",
    ] {
        let pb = PathBuf::from(candidate);
        if pb.exists() {
            return Some(pb);
        }
    }
    None
}

fn extract_vdf_value(line: &str, key: &str) -> Option<String> {
    let trimmed = line.trim();
    let needle = format!("\"{}\"", key);
    if !trimmed.to_ascii_lowercase().starts_with(&needle.to_ascii_lowercase()) {
        return None;
    }
    let rest = &trimmed[needle.len()..].trim_start();
    if !rest.starts_with('"') {
        return None;
    }
    let after_open = &rest[1..];
    let end = after_open.find('"')?;
    Some(after_open[..end].replace("\\\\", "\\"))
}

fn parse_steam_library_folders(steam_root: &Path) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    let mut seen = HashSet::new();

    let push_unique = |p: PathBuf, seen: &mut HashSet<String>, folders: &mut Vec<PathBuf>| {
        if p.join("steamapps").exists() {
            let norm = normalize_path(&p).to_ascii_lowercase();
            if seen.insert(norm) {
                folders.push(p);
            }
        }
    };

    push_unique(steam_root.to_path_buf(), &mut seen, &mut folders);

    let vdf_path = steam_root.join("steamapps").join("libraryfolders.vdf");
    if let Ok(content) = fs::read_to_string(&vdf_path) {
        for line in content.lines() {
            if let Some(path_val) = extract_vdf_value(line, "path") {
                push_unique(PathBuf::from(path_val), &mut seen, &mut folders);
            }
        }
    }

    folders
}

fn find_steam_artwork(
    steam_root: &Path,
    appid: &str,
) -> (Option<String>, Option<String>, Option<String>) {
    let cache_root = steam_root.join("appcache").join("librarycache");
    if !cache_root.exists() {
        return (None, None, None);
    }

    let mut cover: Option<PathBuf> = None;
    let mut hero: Option<PathBuf> = None;
    let mut header: Option<PathBuf> = None;

    let app_dir = cache_root.join(appid);
    if app_dir.is_dir() {
        for entry in WalkDir::new(&app_dir)
            .max_depth(3)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let name = entry
                .file_name()
                .to_string_lossy()
                .to_ascii_lowercase();
            if name == "library_capsule.jpg"
                || name == "library_600x900.jpg"
                || name == "library_capsule_2x.jpg"
            {
                cover = Some(entry.path().to_path_buf());
            } else if name == "library_hero.jpg" || name == "library_hero_2x.jpg" {
                hero = Some(entry.path().to_path_buf());
            } else if name == "library_header.jpg" || name == "header.jpg" {
                header = Some(entry.path().to_path_buf());
            }
        }
    }

    if cover.is_none() {
        for candidate in &[
            format!("{}_library_600x900.jpg", appid),
            format!("{}_library_capsule.jpg", appid),
            format!("{}_header.jpg", appid),
        ] {
            let p = cache_root.join(candidate);
            if p.exists() {
                cover = Some(p);
                break;
            }
        }
    }
    if header.is_none() {
        for candidate in &[
            format!("{}_header.jpg", appid),
            format!("{}_library_header.jpg", appid),
        ] {
            let p = cache_root.join(candidate);
            if p.exists() {
                header = Some(p);
                break;
            }
        }
    }
    if hero.is_none() {
        for candidate in &[
            format!("{}_library_hero.jpg", appid),
            format!("{}_header.jpg", appid),
        ] {
            let p = cache_root.join(candidate);
            if p.exists() {
                hero = Some(p);
                break;
            }
        }
    }

    let final_cover = cover.or_else(|| header.clone());
    let final_hero = hero.or_else(|| header.clone());

    (
        final_cover.map(|p| normalize_path(&p)),
        final_hero.map(|p| normalize_path(&p)),
        header.map(|p| normalize_path(&p)),
    )
}

fn scan_steam(settings: &AppSettings, existing: &ExistingLookup<'_>) -> Vec<Game> {
    let mut games = Vec::new();
    let steam_root = match find_steam_root() {
        Some(r) => r,
        None => return games,
    };

    let libraries = parse_steam_library_folders(&steam_root);
    let now = Utc::now().to_rfc3339();

    for lib in libraries {
        let steamapps = lib.join("steamapps");
        let entries = match fs::read_dir(&steamapps) {
            Ok(e) => e,
            Err(_) => continue,
        };

        for entry in entries.filter_map(|e| e.ok()) {
            let fname = entry.file_name().to_string_lossy().to_string();
            if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                continue;
            }

            let content = match fs::read_to_string(entry.path()) {
                Ok(c) => c,
                Err(_) => continue,
            };

            let mut appid = String::new();
            let mut name = String::new();
            let mut installdir = String::new();
            let mut size_on_disk: u64 = 0;

            for line in content.lines() {
                if appid.is_empty() {
                    if let Some(v) = extract_vdf_value(line, "appid") {
                        appid = v;
                    }
                }
                if name.is_empty() {
                    if let Some(v) = extract_vdf_value(line, "name") {
                        name = v;
                    }
                }
                if installdir.is_empty() {
                    if let Some(v) = extract_vdf_value(line, "installdir") {
                        installdir = v;
                    }
                }
                if size_on_disk == 0 {
                    if let Some(v) = extract_vdf_value(line, "SizeOnDisk") {
                        size_on_disk = v.parse::<u64>().unwrap_or(0);
                    }
                }
            }

            if appid.is_empty() || name.is_empty() || installdir.is_empty() {
                continue;
            }
            if ALWAYS_SKIP_STEAM_IDS.contains(&appid.as_str()) {
                continue;
            }

            let lower_name = name.to_ascii_lowercase();
            if settings.hide_tools_and_soundtracks {
                if STEAM_TOOL_APP_IDS.contains(&appid.as_str())
                    || lower_name.contains("soundtrack")
                    || lower_name.ends_with(" ost")
                    || lower_name.contains("dedicated server")
                    || lower_name.contains("redistributable")
                {
                    continue;
                }
            }

            let full_install_dir = steamapps.join("common").join(&installdir);
            if !full_install_dir.exists() {
                continue;
            }

            let id = format!("steam:{}", appid);
            let install_dir_str = normalize_path(&full_install_dir);
            let (best_exe, match_exes) =
                existing.resolve_executables(&id, &full_install_dir, &install_dir_str, &name);
            let exe_path = match best_exe {
                Some(p) => normalize_path(&p),
                None => continue, // Skip soundtracks/content packs with no executable
            };

            let exe_name = Path::new(&exe_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();

            let (cover_path, hero_path, header_path) = find_steam_artwork(&steam_root, &appid);
            let cover_dims = cover_path.as_deref().and_then(inspect_image_dimensions);
            let icon_data_url =
                existing.resolve_icon(&id, &install_dir_str, &exe_path, cover_path.is_some());

            let final_size = if size_on_disk > 0 {
                size_on_disk
            } else {
                existing.resolve_dir_size(&id, &full_install_dir, &install_dir_str)
            };

            games.push(Game {
                id,
                title: name.clone(),
                executable_path: exe_path.clone(),
                executable_name: exe_name,
                match_executables: match_exes,
                install_dir: install_dir_str.clone(),
                source: GameSource::Steam,
                source_id: Some(appid),
                category: infer_category(&name),
                playtime_seconds: 0,
                last_played: None,
                added_at: now.clone(),
                size_bytes: final_size,
                drive_letter: extract_drive_letter(&install_dir_str),
                is_favorite: false,
                is_installed: true,
                cover_path: cover_path.clone(),
                hero_path,
                header_path,
                cover_width: cover_dims.map(|(w, _)| w),
                cover_height: cover_dims.map(|(_, h)| h),
                cover_source: cover_path.as_ref().map(|_| "Steam Local".to_string()),
                manual_cover: false,
                icon_data_url,
                launch_args: String::new(),
                custom_title: false,
                is_running: false,
                current_session_seconds: 0,
            });
        }
    }

    games
}

fn extract_xml_attr(content: &str, attr: &str) -> Option<String> {
    let needle = format!("{}=\"", attr);
    let idx = content.find(&needle)?;
    let rest = &content[idx + needle.len()..];
    let end = rest.find('"')?;
    let val = rest[..end].trim().to_string();
    if val.is_empty() {
        None
    } else {
        Some(val)
    }
}

fn scan_xbox_games(disks: &[DiskInfo], existing: &ExistingLookup<'_>) -> Vec<Game> {
    let mut games = Vec::new();
    let now = Utc::now().to_rfc3339();

    for disk in disks {
        let xbox_dir = PathBuf::from(&disk.mount_point).join("XboxGames");
        if !xbox_dir.is_dir() {
            continue;
        }
        let entries = match fs::read_dir(&xbox_dir) {
            Ok(e) => e,
            Err(_) => continue,
        };

        for entry in entries.filter_map(|e| e.ok()) {
            let folder = entry.path();
            if !folder.is_dir() {
                continue;
            }
            let folder_name = entry.file_name().to_string_lossy().to_string();
            let lower_folder = folder_name.to_ascii_lowercase();
            if lower_folder == "gamesave" || lower_folder == "shaders" || lower_folder.starts_with('.') {
                continue;
            }

            let content_dir = if folder.join("Content").is_dir() {
                folder.join("Content")
            } else {
                folder.clone()
            };

            let mut title = folder_name.clone();
            let mut explicit_exe: Option<PathBuf> = None;
            let mut cover_path: Option<String> = None;
            let mut hero_path: Option<String> = None;

            let config_path = content_dir.join("MicrosoftGame.config");
            if let Ok(xml) = fs::read_to_string(&config_path) {
                if let Some(dn) = extract_xml_attr(&xml, "DefaultDisplayName") {
                    if !dn.starts_with("ms-resource:") {
                        title = dn;
                    }
                }
                if let Some(exe_rel) = extract_xml_attr(&xml, "Name") {
                    if exe_rel.to_ascii_lowercase().ends_with(".exe") {
                        let cand = content_dir.join(&exe_rel);
                        if cand.exists() {
                            explicit_exe = Some(cand);
                        }
                    }
                }
                for logo_attr in &["StoreLogo", "Square150x150Logo", "Square480x480Logo"] {
                    if let Some(rel) = extract_xml_attr(&xml, logo_attr) {
                        let cand = content_dir.join(&rel);
                        if cand.exists() {
                            cover_path = Some(normalize_path(&cand));
                            break;
                        }
                    }
                }
                if let Some(rel) = extract_xml_attr(&xml, "SplashScreenImage") {
                    let cand = content_dir.join(&rel);
                    if cand.exists() {
                        hero_path = Some(normalize_path(&cand));
                    }
                }
            }

            let install_dir_str = normalize_path(&folder);
            let slug = folder_name
                .to_ascii_lowercase()
                .replace(|c: char| !c.is_ascii_alphanumeric(), "_");
            let id = format!(
                "xbox:{}:{}",
                disk.letter.trim_end_matches(':').to_ascii_lowercase(),
                slug
            );

            let (discovered_exe, mut match_exes) =
                existing.resolve_executables(&id, &content_dir, &install_dir_str, &title);
            let final_exe = explicit_exe.or(discovered_exe);
            let exe_path = match final_exe {
                Some(p) => normalize_path(&p),
                None => continue,
            };

            let exe_name = Path::new(&exe_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !match_exes.contains(&exe_name) {
                match_exes.push(exe_name.clone());
            }

            let cover_dims = cover_path.as_deref().and_then(inspect_image_dimensions);
            let icon_data_url =
                existing.resolve_icon(&id, &install_dir_str, &exe_path, cover_path.is_some());

            games.push(Game {
                id: id.clone(),
                title: title.clone(),
                executable_path: exe_path,
                executable_name: exe_name,
                match_executables: match_exes,
                install_dir: install_dir_str.clone(),
                source: GameSource::Xbox,
                source_id: Some(folder_name),
                category: infer_category(&title),
                playtime_seconds: 0,
                last_played: None,
                added_at: now.clone(),
                size_bytes: existing.resolve_dir_size(&id, &folder, &install_dir_str),
                drive_letter: extract_drive_letter(&install_dir_str),
                is_favorite: false,
                is_installed: true,
                cover_path: cover_path.clone(),
                hero_path,
                header_path: None,
                cover_width: cover_dims.map(|(w, _)| w),
                cover_height: cover_dims.map(|(_, h)| h),
                cover_source: cover_path.as_ref().map(|_| "Xbox Local".to_string()),
                manual_cover: false,
                icon_data_url,
                launch_args: String::new(),
                custom_title: false,
                is_running: false,
                current_session_seconds: 0,
            });
        }
    }

    games
}

fn scan_epic_games(existing: &ExistingLookup<'_>) -> Vec<Game> {
    let mut games = Vec::new();
    let manifests_dir = PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    if !manifests_dir.is_dir() {
        return games;
    }

    let now = Utc::now().to_rfc3339();
    let entries = match fs::read_dir(&manifests_dir) {
        Ok(e) => e,
        Err(_) => return games,
    };

    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("item") {
            continue;
        }
        let raw = match fs::read_to_string(&path) {
            Ok(r) => r,
            Err(_) => continue,
        };
        let val: serde_json::Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(_) => continue,
        };

        if val
            .get("bIsIncompleteInstall")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            continue;
        }

        let app_name = match val.get("AppName").and_then(|v| v.as_str()) {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => continue,
        };
        let title = val
            .get("DisplayName")
            .and_then(|v| v.as_str())
            .unwrap_or(&app_name)
            .to_string();
        let install_loc = match val.get("InstallLocation").and_then(|v| v.as_str()) {
            Some(s) if !s.is_empty() => PathBuf::from(s),
            _ => continue,
        };
        if !install_loc.exists() {
            continue;
        }

        let id = format!("epic:{}", app_name.to_ascii_lowercase());
        let install_dir_str = normalize_path(&install_loc);

        let launch_exe_rel = val
            .get("LaunchExecutable")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let explicit_exe = if !launch_exe_rel.is_empty() {
            let p = install_loc.join(launch_exe_rel);
            if p.exists() {
                Some(p)
            } else {
                None
            }
        } else {
            None
        };

        let (discovered, mut match_exes) =
            existing.resolve_executables(&id, &install_loc, &install_dir_str, &title);
        let exe_path = match explicit_exe.or(discovered) {
            Some(p) => normalize_path(&p),
            None => continue,
        };
        let exe_name = Path::new(&exe_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !match_exes.contains(&exe_name) {
            match_exes.push(exe_name.clone());
        }

        let size_bytes = val
            .get("InstallSize")
            .and_then(|v| v.as_u64())
            .filter(|&s| s > 0)
            .unwrap_or_else(|| existing.resolve_dir_size(&id, &install_loc, &install_dir_str));

        let icon_data_url = existing.resolve_icon(&id, &install_dir_str, &exe_path, false);

        games.push(Game {
            id,
            title: title.clone(),
            executable_path: exe_path,
            executable_name: exe_name,
            match_executables: match_exes,
            install_dir: install_dir_str.clone(),
            source: GameSource::Epic,
            source_id: Some(app_name),
            category: infer_category(&title),
            playtime_seconds: 0,
            last_played: None,
            added_at: now.clone(),
            size_bytes,
            drive_letter: extract_drive_letter(&install_dir_str),
            is_favorite: false,
            is_installed: true,
            cover_path: None,
            hero_path: None,
            header_path: None,
            cover_width: None,
            cover_height: None,
            cover_source: None,
            manual_cover: false,
            icon_data_url,
            launch_args: String::new(),
            custom_title: false,
            is_running: false,
            current_session_seconds: 0,
        });
    }

    games
}

fn scan_gog_games(existing: &ExistingLookup<'_>) -> Vec<Game> {
    let mut games = Vec::new();
    let now = Utc::now().to_rfc3339();
    let base = r"SOFTWARE\WOW6432Node\GOG.com\Games";
    for sub in enum_reg_subkeys(HKEY_LOCAL_MACHINE, base) {
        let key_path = format!(r"{}\{}", base, sub);
        let title = match read_reg_string(HKEY_LOCAL_MACHINE, &key_path, "gameName") {
            Some(t) => t,
            None => continue,
        };
        let path_str = match read_reg_string(HKEY_LOCAL_MACHINE, &key_path, "path") {
            Some(p) => p,
            None => continue,
        };
        let install_dir = PathBuf::from(&path_str);
        if !install_dir.exists() {
            continue;
        }
        let id = format!("gog:{}", sub);
        let install_dir_str = normalize_path(&install_dir);
        let explicit_exe = read_reg_string(HKEY_LOCAL_MACHINE, &key_path, "exe")
            .map(PathBuf::from)
            .filter(|p| p.exists());
        let (discovered, mut match_exes) =
            existing.resolve_executables(&id, &install_dir, &install_dir_str, &title);
        let exe_path = match explicit_exe.or(discovered) {
            Some(p) => normalize_path(&p),
            None => continue,
        };
        let exe_name = Path::new(&exe_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !match_exes.contains(&exe_name) {
            match_exes.push(exe_name.clone());
        }
        let icon_data_url = existing.resolve_icon(&id, &install_dir_str, &exe_path, false);

        games.push(Game {
            id: id.clone(),
            title: title.clone(),
            executable_path: exe_path,
            executable_name: exe_name,
            match_executables: match_exes,
            install_dir: install_dir_str.clone(),
            source: GameSource::Gog,
            source_id: Some(sub),
            category: infer_category(&title),
            playtime_seconds: 0,
            last_played: None,
            added_at: now.clone(),
            size_bytes: existing.resolve_dir_size(&id, &install_dir, &install_dir_str),
            drive_letter: extract_drive_letter(&install_dir_str),
            is_favorite: false,
            is_installed: true,
            cover_path: None,
            hero_path: None,
            header_path: None,
            cover_width: None,
            cover_height: None,
            cover_source: None,
            manual_cover: false,
            icon_data_url,
            launch_args: String::new(),
            custom_title: false,
            is_running: false,
            current_session_seconds: 0,
        });
    }
    games
}

fn scan_ubisoft_games(existing: &ExistingLookup<'_>) -> Vec<Game> {
    let mut games = Vec::new();
    let now = Utc::now().to_rfc3339();
    let base = r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs";
    for sub in enum_reg_subkeys(HKEY_LOCAL_MACHINE, base) {
        let key_path = format!(r"{}\{}", base, sub);
        let install_dir_raw = match read_reg_string(HKEY_LOCAL_MACHINE, &key_path, "InstallDir") {
            Some(p) => p,
            None => continue,
        };
        let install_dir = PathBuf::from(&install_dir_raw);
        if !install_dir.exists() {
            continue;
        }
        let id = format!("ubisoft:{}", sub);
        let install_dir_str = normalize_path(&install_dir);
        let title = install_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&sub)
            .to_string();
        let (discovered, match_exes) =
            existing.resolve_executables(&id, &install_dir, &install_dir_str, &title);
        let exe_path = match discovered {
            Some(p) => normalize_path(&p),
            None => continue,
        };
        let exe_name = Path::new(&exe_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let icon_data_url = existing.resolve_icon(&id, &install_dir_str, &exe_path, false);

        games.push(Game {
            id: id.clone(),
            title: title.clone(),
            executable_path: exe_path,
            executable_name: exe_name,
            match_executables: match_exes,
            install_dir: install_dir_str.clone(),
            source: GameSource::Ubisoft,
            source_id: Some(sub),
            category: infer_category(&title),
            playtime_seconds: 0,
            last_played: None,
            added_at: now.clone(),
            size_bytes: existing.resolve_dir_size(&id, &install_dir, &install_dir_str),
            drive_letter: extract_drive_letter(&install_dir_str),
            is_favorite: false,
            is_installed: true,
            cover_path: None,
            hero_path: None,
            header_path: None,
            cover_width: None,
            cover_height: None,
            cover_source: None,
            manual_cover: false,
            icon_data_url,
            launch_args: String::new(),
            custom_title: false,
            is_running: false,
            current_session_seconds: 0,
        });
    }
    games
}

fn scan_rockstar_games(existing: &ExistingLookup<'_>) -> Vec<Game> {
    let mut games = Vec::new();
    let now = Utc::now().to_rfc3339();
    let base = r"SOFTWARE\WOW6432Node\Rockstar Games";
    for sub in enum_reg_subkeys(HKEY_LOCAL_MACHINE, base) {
        let lower_sub = sub.to_ascii_lowercase();
        if lower_sub.contains("launcher") || lower_sub.contains("social club") {
            continue;
        }
        let key_path = format!(r"{}\{}", base, sub);
        let folder_raw = read_reg_string(HKEY_LOCAL_MACHINE, &key_path, "InstallFolder")
            .or_else(|| read_reg_string(HKEY_LOCAL_MACHINE, &key_path, "InstallFolderEpic"))
            .or_else(|| read_reg_string(HKEY_LOCAL_MACHINE, &key_path, "InstallFolderSteam"));
        let install_dir = match folder_raw {
            Some(p) => PathBuf::from(p),
            None => continue,
        };
        if !install_dir.exists() {
            continue;
        }
        let slug = sub
            .to_ascii_lowercase()
            .replace(|c: char| !c.is_ascii_alphanumeric(), "_");
        let id = format!("rockstar:{}", slug);
        let install_dir_str = normalize_path(&install_dir);
        let (discovered, match_exes) =
            existing.resolve_executables(&id, &install_dir, &install_dir_str, &sub);
        let exe_path = match discovered {
            Some(p) => normalize_path(&p),
            None => continue,
        };
        let exe_name = Path::new(&exe_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let icon_data_url = existing.resolve_icon(&id, &install_dir_str, &exe_path, false);

        games.push(Game {
            id: id.clone(),
            title: sub.clone(),
            executable_path: exe_path,
            executable_name: exe_name,
            match_executables: match_exes,
            install_dir: install_dir_str.clone(),
            source: GameSource::Rockstar,
            source_id: Some(sub.clone()),
            category: infer_category(&sub),
            playtime_seconds: 0,
            last_played: None,
            added_at: now.clone(),
            size_bytes: existing.resolve_dir_size(&id, &install_dir, &install_dir_str),
            drive_letter: extract_drive_letter(&install_dir_str),
            is_favorite: false,
            is_installed: true,
            cover_path: None,
            hero_path: None,
            header_path: None,
            cover_width: None,
            cover_height: None,
            cover_source: None,
            manual_cover: false,
            icon_data_url,
            launch_args: String::new(),
            custom_title: false,
            is_running: false,
            current_session_seconds: 0,
        });
    }
    games
}

fn find_folder_artwork(dir: &Path) -> (Option<String>, Option<String>) {
    let mut cover = None;
    let mut hero = None;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let is_img = name.ends_with(".jpg")
                || name.ends_with(".jpeg")
                || name.ends_with(".png")
                || name.ends_with(".webp");
            if !is_img {
                continue;
            }
            if name.contains("cover") || name.contains("poster") || name.contains("boxart") {
                cover = Some(normalize_path(&p));
            } else if name.contains("hero") || name.contains("banner") || name.contains("wallpaper") {
                hero = Some(normalize_path(&p));
            }
        }
    }
    (cover, hero)
}

fn scan_local_directories(
    custom_dirs: &[String],
    disks: &[DiskInfo],
    existing: &ExistingLookup<'_>,
) -> Vec<Game> {
    let mut games = Vec::new();
    let now = Utc::now().to_rfc3339();
    let mut dirs_to_scan: Vec<PathBuf> = Vec::new();
    let mut seen_dirs: HashSet<String> = HashSet::new();

    // Standard user game directories across all detected fixed drives
    for disk in disks {
        for standard_name in &["Jogos", "Games", "PC Games"] {
            let cand = PathBuf::from(&disk.mount_point).join(standard_name);
            if cand.is_dir() {
                let norm = normalize_path(&cand).to_ascii_lowercase();
                if seen_dirs.insert(norm) {
                    dirs_to_scan.push(cand);
                }
            }
        }
    }

    // User-configured custom directories
    for custom in custom_dirs {
        let p = PathBuf::from(custom);
        if p.is_dir() {
            let norm = normalize_path(&p).to_ascii_lowercase();
            if seen_dirs.insert(norm) {
                dirs_to_scan.push(p);
            }
        }
    }

    for root_dir in dirs_to_scan {
        // First check if the directory itself directly contains a single game executable (e.g., user added H:\GTAVEnhanced)
        let is_custom = custom_dirs
            .iter()
            .any(|c| normalize_path(Path::new(c)).eq_ignore_ascii_case(&normalize_path(&root_dir)));

        if is_custom {
            let direct_exes: Vec<PathBuf> = fs::read_dir(&root_dir)
                .ok()
                .into_iter()
                .flatten()
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.is_file() && !is_blacklisted_exe(p))
                .collect();

            if !direct_exes.is_empty() {
                let title = root_dir
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Jogo Local")
                    .to_string();
                let install_dir_str = normalize_path(&root_dir);
                let slug = install_dir_str
                    .to_ascii_lowercase()
                    .replace(|c: char| !c.is_ascii_alphanumeric(), "_");
                let id = format!("local:{}", slug);
                let (best_exe, match_exes) =
                    existing.resolve_executables(&id, &root_dir, &install_dir_str, &title);
                if let Some(exe) = best_exe {
                    let exe_path = normalize_path(&exe);
                    let exe_name = exe
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    let (cover_path, hero_path) = find_folder_artwork(&root_dir);
                    let cover_dims = cover_path.as_deref().and_then(inspect_image_dimensions);
                    let icon_data_url = existing.resolve_icon(
                        &id,
                        &install_dir_str,
                        &exe_path,
                        cover_path.is_some(),
                    );

                    games.push(Game {
                        id: id.clone(),
                        title: title.clone(),
                        executable_path: exe_path,
                        executable_name: exe_name,
                        match_executables: match_exes,
                        install_dir: install_dir_str.clone(),
                        source: GameSource::LocalFolder,
                        source_id: None,
                        category: infer_category(&title),
                        playtime_seconds: 0,
                        last_played: None,
                        added_at: now.clone(),
                        size_bytes: existing.resolve_dir_size(&id, &root_dir, &install_dir_str),
                        drive_letter: extract_drive_letter(&install_dir_str),
                        is_favorite: false,
                        is_installed: true,
                        cover_path: cover_path.clone(),
                        hero_path,
                        header_path: None,
                        cover_width: cover_dims.map(|(w, _)| w),
                        cover_height: cover_dims.map(|(_, h)| h),
                        cover_source: cover_path.as_ref().map(|_| "Pasta Local".to_string()),
                        manual_cover: false,
                        icon_data_url,
                        launch_args: String::new(),
                        custom_title: false,
                        is_running: false,
                        current_session_seconds: 0,
                    });
                    continue;
                }
            }
        }

        // Otherwise inspect immediate subfolders as individual game installations
        let entries = match fs::read_dir(&root_dir) {
            Ok(e) => e,
            Err(_) => continue,
        };

        for entry in entries.filter_map(|e| e.ok()) {
            let sub = entry.path();
            if !sub.is_dir() {
                continue;
            }
            let folder_name = entry.file_name().to_string_lossy().to_string();
            let lower_folder = folder_name.to_ascii_lowercase();
            // Skip repack/installer archive folders
            if lower_folder.contains("repack")
                || lower_folder.contains("installer")
                || lower_folder.contains("fitgirl")
                || lower_folder.contains("setup")
                || lower_folder.starts_with('.')
            {
                continue;
            }

            let install_dir_str = normalize_path(&sub);
            let slug = install_dir_str
                .to_ascii_lowercase()
                .replace(|c: char| !c.is_ascii_alphanumeric(), "_");
            let id = format!("local:{}", slug);

            let (best_exe, match_exes) =
                existing.resolve_executables(&id, &sub, &install_dir_str, &folder_name);
            let exe = match best_exe {
                Some(p) => p,
                None => continue,
            };

            let exe_path = normalize_path(&exe);
            let exe_name = exe
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let (cover_path, hero_path) = find_folder_artwork(&sub);
            let cover_dims = cover_path.as_deref().and_then(inspect_image_dimensions);
            let icon_data_url =
                existing.resolve_icon(&id, &install_dir_str, &exe_path, cover_path.is_some());

            games.push(Game {
                id: id.clone(),
                title: folder_name.clone(),
                executable_path: exe_path,
                executable_name: exe_name,
                match_executables: match_exes,
                install_dir: install_dir_str.clone(),
                source: GameSource::LocalFolder,
                source_id: None,
                category: infer_category(&folder_name),
                playtime_seconds: 0,
                last_played: None,
                added_at: now.clone(),
                size_bytes: existing.resolve_dir_size(&id, &sub, &install_dir_str),
                drive_letter: extract_drive_letter(&install_dir_str),
                is_favorite: false,
                is_installed: true,
                cover_path: cover_path.clone(),
                hero_path,
                header_path: None,
                cover_width: cover_dims.map(|(w, _)| w),
                cover_height: cover_dims.map(|(_, h)| h),
                cover_source: cover_path.as_ref().map(|_| "Pasta Local".to_string()),
                manual_cover: false,
                icon_data_url,
                launch_args: String::new(),
                custom_title: false,
                is_running: false,
                current_session_seconds: 0,
            });
        }
    }

    games
}

/// Run full local scan across all real PC game libraries in parallel, reusing cached
/// sizes/icons/executables for unchanged installations without inventing or mocking any game.
pub fn scan_all_local_games(
    existing_games: &[Game],
    settings: &AppSettings,
) -> (Vec<Game>, usize, usize, Vec<String>) {
    let sources_checked = vec![
        "Steam".to_string(),
        "Xbox / PC".to_string(),
        "Epic Games".to_string(),
        "GOG Galaxy".to_string(),
        "Ubisoft Connect".to_string(),
        "Rockstar Games".to_string(),
        "Pastas Locais".to_string(),
    ];

    let disks = get_system_disks();
    let existing_lookup = ExistingLookup::new(existing_games);

    let (steam_g, xbox_g, epic_g, gog_g, ubisoft_g, rockstar_g, local_g) = std::thread::scope(|s| {
        let h_steam = s.spawn(|| scan_steam(settings, &existing_lookup));
        let h_xbox = s.spawn(|| scan_xbox_games(&disks, &existing_lookup));
        let h_epic = s.spawn(|| scan_epic_games(&existing_lookup));
        let h_gog = s.spawn(|| scan_gog_games(&existing_lookup));
        let h_ubi = s.spawn(|| scan_ubisoft_games(&existing_lookup));
        let h_rock = s.spawn(|| scan_rockstar_games(&existing_lookup));
        let local = scan_local_directories(&settings.custom_scan_dirs, &disks, &existing_lookup);
        (
            h_steam.join().unwrap_or_default(),
            h_xbox.join().unwrap_or_default(),
            h_epic.join().unwrap_or_default(),
            h_gog.join().unwrap_or_default(),
            h_ubi.join().unwrap_or_default(),
            h_rock.join().unwrap_or_default(),
            local,
        )
    });

    let mut discovered: Vec<Game> = Vec::with_capacity(
        steam_g.len()
            + xbox_g.len()
            + epic_g.len()
            + gog_g.len()
            + ubisoft_g.len()
            + rockstar_g.len()
            + local_g.len(),
    );
    discovered.extend(steam_g);
    discovered.extend(xbox_g);
    discovered.extend(epic_g);
    discovered.extend(gog_g);
    discovered.extend(ubisoft_g);
    discovered.extend(rockstar_g);
    discovered.extend(local_g);

    // Deduplicate discovered games by canonical executable path and by normalized title+source
    let mut unique_discovered: Vec<Game> = Vec::new();
    let mut seen_exe_paths: HashSet<String> = HashSet::new();
    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut seen_xbox_titles: HashSet<String> = HashSet::new();

    for g in discovered {
        let exe_key = g.executable_path.to_ascii_lowercase();
        if !seen_ids.insert(g.id.clone()) || !seen_exe_paths.insert(exe_key) {
            continue;
        }
        // Prevent duplicate XboxGames mirroring between C:\XboxGames and H:\XboxGames for the exact same app title
        if g.source == GameSource::Xbox {
            let title_key = g.title.to_ascii_lowercase();
            if !seen_xbox_titles.insert(title_key) {
                continue;
            }
        }
        unique_discovered.push(g);
    }

    // Index existing games by id and by lowercase exe path so we preserve playtime, favorites & user edits
    let mut existing_by_id: HashMap<String, Game> = HashMap::new();
    let mut existing_by_exe: HashMap<String, String> = HashMap::new();
    for g in existing_games {
        existing_by_id.insert(g.id.clone(), g.clone());
        existing_by_exe.insert(g.executable_path.to_ascii_lowercase(), g.id.clone());
    }

    let mut merged: Vec<Game> = Vec::new();
    let mut consumed_existing_ids: HashSet<String> = HashSet::new();
    let mut newly_added = 0usize;
    let mut updated = 0usize;

    for mut found in unique_discovered {
        let matched_existing_id = if existing_by_id.contains_key(&found.id) {
            Some(found.id.clone())
        } else {
            existing_by_exe
                .get(&found.executable_path.to_ascii_lowercase())
                .cloned()
        };

        if let Some(prev_id) = matched_existing_id {
            if let Some(prev) = existing_by_id.get(&prev_id) {
                consumed_existing_ids.insert(prev_id);
                // Preserve user data & accumulated playtime
                found.id = prev.id.clone();
                found.playtime_seconds = prev.playtime_seconds;
                found.last_played = prev.last_played.clone();
                found.added_at = prev.added_at.clone();
                found.is_favorite = prev.is_favorite;
                found.launch_args = prev.launch_args.clone();
                found.custom_title = prev.custom_title;
                if prev.custom_title {
                    found.title = prev.title.clone();
                }
                if !prev.category.is_empty() && prev.source == GameSource::Manual {
                    found.category = prev.category.clone();
                }
                // Preserve manual or already-cached high-resolution cover & hero across rescans
                if prev.manual_cover {
                    found.cover_path = prev.cover_path.clone();
                    found.cover_width = prev.cover_width;
                    found.cover_height = prev.cover_height;
                    found.cover_source = prev.cover_source.clone();
                    found.manual_cover = true;
                } else if let Some(ref prev_cover) = prev.cover_path {
                    if Path::new(prev_cover).exists() {
                        let prev_pixels = prev.cover_width.unwrap_or(0) as u64
                            * prev.cover_height.unwrap_or(0) as u64;
                        let new_pixels = found.cover_width.unwrap_or(0) as u64
                            * found.cover_height.unwrap_or(0) as u64;
                        if found.cover_path.is_none() || prev_pixels >= new_pixels {
                            found.cover_path = Some(prev_cover.clone());
                            found.cover_width = prev.cover_width;
                            found.cover_height = prev.cover_height;
                            found.cover_source = prev.cover_source.clone();
                        }
                    }
                }
                if prev.hero_path.as_deref().map(|p| Path::new(p).exists()).unwrap_or(false)
                    && (found.hero_path.is_none() || prev.source != GameSource::Steam)
                {
                    found.hero_path = prev.hero_path.clone();
                }
                if prev.header_path.is_some() && found.header_path.is_none() {
                    found.header_path = prev.header_path.clone();
                }
                if prev.icon_data_url.is_some() && found.icon_data_url.is_none() {
                    found.icon_data_url = prev.icon_data_url.clone();
                }
                found.is_running = prev.is_running;
                found.current_session_seconds = prev.current_session_seconds;
                updated += 1;
            }
        } else {
            newly_added += 1;
        }
        merged.push(found);
    }

    // Keep all manual games and any previously tracked games that were not in this scan
    for prev in existing_games {
        if consumed_existing_ids.contains(&prev.id) {
            continue;
        }
        let mut kept = prev.clone();
        kept.is_installed = !kept.executable_path.is_empty()
            && Path::new(&kept.executable_path).exists();
        // Keep manual games always, and keep previously scanned games that have playtime or are favorited
        if kept.source == GameSource::Manual || kept.is_installed || kept.playtime_seconds > 0 || kept.is_favorite {
            merged.push(kept);
        }
    }

    // Sort cleanly: currently running first, then recently played, then alphabetical
    merged.sort_by(|a, b| {
        b.is_running
            .cmp(&a.is_running)
            .then_with(|| b.last_played.cmp(&a.last_played))
            .then_with(|| a.title.to_ascii_lowercase().cmp(&b.title.to_ascii_lowercase()))
    });

    (merged, newly_added, updated, sources_checked)
}
