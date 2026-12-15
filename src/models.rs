use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GameSource {
    Steam,
    Xbox,
    Epic,
    Gog,
    Ubisoft,
    Ea,
    Riot,
    Rockstar,
    LocalFolder,
    Manual,
}

impl GameSource {
    pub fn display_label(&self) -> &'static str {
        match self {
            GameSource::Steam => "Steam",
            GameSource::Xbox => "Xbox / PC",
            GameSource::Epic => "Epic Games",
            GameSource::Gog => "GOG Galaxy",
            GameSource::Ubisoft => "Ubisoft Connect",
            GameSource::Ea => "EA App",
            GameSource::Riot => "Riot Games",
            GameSource::Rockstar => "Rockstar Games",
            GameSource::LocalFolder => "Pasta Local",
            GameSource::Manual => "Manual",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Game {
    pub id: String,
    pub title: String,
    pub executable_path: String,
    pub executable_name: String,
    #[serde(default)]
    pub match_executables: Vec<String>,
    pub install_dir: String,
    pub source: GameSource,
    pub source_id: Option<String>,
    pub category: String,
    pub playtime_seconds: u64,
    pub last_played: Option<String>,
    pub added_at: String,
    pub size_bytes: u64,
    pub drive_letter: Option<String>,
    pub is_favorite: bool,
    pub is_installed: bool,
    pub cover_path: Option<String>,
    pub hero_path: Option<String>,
    #[serde(default)]
    pub header_path: Option<String>,
    #[serde(default)]
    pub cover_width: Option<u32>,
    #[serde(default)]
    pub cover_height: Option<u32>,
    #[serde(default)]
    pub cover_source: Option<String>,
    #[serde(default)]
    pub manual_cover: bool,
    pub icon_data_url: Option<String>,
    #[serde(default)]
    pub launch_args: String,
    #[serde(default)]
    pub custom_title: bool,
    #[serde(default, skip_serializing)]
    pub is_running: bool,
    #[serde(default, skip_serializing)]
    pub current_session_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DiskInfo {
    pub letter: String,
    pub mount_point: String,
    pub label: String,
    pub disk_type: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
    pub used_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct InterfaceSettings {
    /// "dark" | "light" | "auto"
    #[serde(default = "default_theme_mode")]
    pub theme_mode: String,
    /// Accent hex color (e.g. "#1261d1")
    #[serde(default = "default_accent_color")]
    pub accent_color: String,
    /// "ocean" | "glacier" | "deep_cobalt" | "slate" | "custom"
    #[serde(default = "default_surface_preset")]
    pub surface_preset: String,
    /// Custom background/surface tint hex when surface_preset == "custom"
    #[serde(default = "default_custom_surface_color")]
    pub custom_surface_color: String,
    /// Frosted surface opacity (0.25 .. 0.90)
    #[serde(default = "default_glass_opacity")]
    pub glass_opacity: f64,
    /// Backdrop blur intensity in px (6 .. 32)
    #[serde(default = "default_glass_blur")]
    pub glass_blur_px: u32,
    /// Element corner radius in px (4 .. 24)
    #[serde(default = "default_border_radius")]
    pub border_radius_px: u32,
    /// Global UI font scale in percent (85 .. 120)
    #[serde(default = "default_font_scale")]
    pub font_scale_pct: u32,
    /// Library card min-width in px (145 .. 240)
    #[serde(default = "default_card_size")]
    pub card_size_px: u32,
    /// Cover aspect ratio: "2:3" | "3:4" | "16:9" | "1:1"
    #[serde(default = "default_cover_aspect")]
    pub cover_aspect: String,
}

fn default_theme_mode() -> String {
    "dark".to_string()
}

fn default_accent_color() -> String {
    "#1261d1".to_string()
}

fn default_surface_preset() -> String {
    "ocean".to_string()
}

fn default_custom_surface_color() -> String {
    "#0a2548".to_string()
}

fn default_glass_opacity() -> f64 {
    0.52
}

fn default_glass_blur() -> u32 {
    18
}

fn default_border_radius() -> u32 {
    14
}

fn default_font_scale() -> u32 {
    100
}

fn default_card_size() -> u32 {
    178
}

fn default_cover_aspect() -> String {
    "2:3".to_string()
}

impl Default for InterfaceSettings {
    fn default() -> Self {
        Self {
            theme_mode: default_theme_mode(),
            accent_color: default_accent_color(),
            surface_preset: default_surface_preset(),
            custom_surface_color: default_custom_surface_color(),
            glass_opacity: default_glass_opacity(),
            glass_blur_px: default_glass_blur(),
            border_radius_px: default_border_radius(),
            font_scale_pct: default_font_scale(),
            card_size_px: default_card_size(),
            cover_aspect: default_cover_aspect(),
        }
    }
}

impl InterfaceSettings {
    pub fn sanitize(&mut self) {
        if !matches!(self.theme_mode.as_str(), "dark" | "light" | "auto") {
            self.theme_mode = default_theme_mode();
        }
        if !is_valid_hex(&self.accent_color) {
            self.accent_color = default_accent_color();
        }
        if !matches!(
            self.surface_preset.as_str(),
            "ocean" | "glacier" | "deep_cobalt" | "slate" | "custom"
        ) {
            self.surface_preset = default_surface_preset();
        }
        if !is_valid_hex(&self.custom_surface_color) {
            self.custom_surface_color = default_custom_surface_color();
        }
        self.glass_opacity = self.glass_opacity.clamp(0.25, 0.90);
        self.glass_blur_px = self.glass_blur_px.clamp(6, 32);
        self.border_radius_px = self.border_radius_px.clamp(4, 24);
        self.font_scale_pct = self.font_scale_pct.clamp(85, 120);
        self.card_size_px = self.card_size_px.clamp(145, 240);
        if !matches!(self.cover_aspect.as_str(), "2:3" | "3:4" | "16:9" | "1:1") {
            self.cover_aspect = default_cover_aspect();
        }
    }
}

fn is_valid_hex(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppSettings {
    pub theme: String,
    pub start_with_windows: bool,
    pub minimize_to_tray: bool,
    pub auto_scan_on_startup: bool,
    #[serde(default = "default_true")]
    pub auto_fetch_covers: bool,
    #[serde(default = "default_true")]
    pub hide_tools_and_soundtracks: bool,
    #[serde(default = "default_poll_interval")]
    pub process_poll_interval_secs: u64,
    #[serde(default)]
    pub custom_scan_dirs: Vec<String>,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub interface: InterfaceSettings,
    /// Optional user-provided SteamGridDB API key stored strictly locally (never sent to frontend logs/bundles)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steamgriddb_api_key: Option<String>,
    /// Automatically check GitHub Releases every 24 hours
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    /// RFC3339 timestamp of the last successful GitHub Releases check
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_update_check_at: Option<String>,
    /// Optional version tag the user chose to skip prompting for
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skipped_update_version: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_poll_interval() -> u64 {
    2
}

fn default_language() -> String {
    "pt-BR".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            start_with_windows: false,
            minimize_to_tray: true,
            auto_scan_on_startup: true,
            auto_fetch_covers: true,
            hide_tools_and_soundtracks: true,
            process_poll_interval_secs: 2,
            custom_scan_dirs: Vec::new(),
            language: "pt-BR".to_string(),
            interface: InterfaceSettings::default(),
            steamgriddb_api_key: None,
            auto_check_updates: true,
            last_update_check_at: None,
            skipped_update_version: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppData {
    pub version: u32,
    pub games: Vec<Game>,
    pub settings: AppSettings,
    pub last_scan_at: Option<String>,
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            version: 2,
            games: Vec::new(),
            settings: AppSettings::default(),
            last_scan_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResult {
    pub total_found: usize,
    pub newly_added: usize,
    pub updated: usize,
    pub sources_checked: Vec<String>,
    pub games: Vec<Game>,
    pub scanned_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddManualGameInput {
    pub title: String,
    pub executable_path: String,
    pub category: Option<String>,
    pub cover_path: Option<String>,
    pub launch_args: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateGameInput {
    pub id: String,
    pub title: Option<String>,
    pub executable_path: Option<String>,
    pub category: Option<String>,
    pub cover_path: Option<String>,
    pub hero_path: Option<String>,
    pub launch_args: Option<String>,
    pub is_favorite: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveGameProgress {
    pub id: String,
    pub title: String,
    pub playtime_seconds: u64,
    pub current_session_seconds: u64,
    pub last_played: Option<String>,
    pub is_running: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaytimeTickPayload {
    pub active_game_ids: Vec<String>,
    pub updates: Vec<ActiveGameProgress>,
    pub total_monitored_games: usize,
    pub checked_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameCoverUpdatedPayload {
    pub game_id: String,
    pub cover_path: Option<String>,
    pub hero_path: Option<String>,
    pub header_path: Option<String>,
    pub cover_width: Option<u32>,
    pub cover_height: Option<u32>,
    pub cover_source: Option<String>,
    pub manual_cover: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CoverSyncProgressPayload {
    pub total: usize,
    pub completed: usize,
    pub updated: usize,
    pub in_progress: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CoverCacheStats {
    pub cached_files: usize,
    pub total_bytes: u64,
    pub cache_dir: String,
    pub has_steamgriddb_key: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapState {
    pub games: Vec<Game>,
    pub disks: Vec<DiskInfo>,
    pub settings: AppSettings,
    pub last_scan_at: Option<String>,
    pub data_path: String,
}
