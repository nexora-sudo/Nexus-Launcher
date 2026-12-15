use crate::events::{AppEvent, EventBus};
use crate::icon_extract::inspect_image_dimensions;
use crate::models::{
    AppData, CoverCacheStats, CoverSyncProgressPayload, Game, GameCoverUpdatedPayload, GameSource,
};
use crate::scanner::normalize_path;
use crate::storage::{resolve_data_dir, save_data};
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use image::imageops::FilterType;
use image::{DynamicImage, ImageReader};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

pub const MIN_COVER_WIDTH: u32 = 600;
pub const MIN_COVER_HEIGHT: u32 = 900;
pub const PREFERRED_COVER_WIDTH: u32 = 1000;
pub const PREFERRED_COVER_HEIGHT: u32 = 1500;
pub const MIN_HERO_WIDTH: u32 = 1200;
pub const MIN_HERO_HEIGHT: u32 = 400;

static COVER_SYNC_RUNNING: AtomicBool = AtomicBool::new(false);

const NOISE_EDITION_TOKENS: &[&str] = &[
    "pack",
    "bundle",
    "dlc",
    "soundtrack",
    "ost",
    "demo",
    "trial",
    "beta",
    "coins",
    "vbucks",
    "points",
    "season",
    "pass",
    "upgrade",
    "addon",
    "starter",
    "currency",
    "skin",
    "outfit",
    "cosmetic",
    "expansion",
    "legends",
    "dungeons",
    "preview",
    "story",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverCacheEntry {
    pub cover_file: Option<String>,
    pub hero_file: Option<String>,
    pub header_file: Option<String>,
    pub cover_width: Option<u32>,
    pub cover_height: Option<u32>,
    pub source: String,
    pub fetched_at: String,
    /// "ok" | "not_found" | "error"
    pub status: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct CoverCacheIndex {
    pub version: u32,
    pub entries: HashMap<String, CoverCacheEntry>,
}

#[derive(Debug, Clone)]
pub struct ResolvedCover {
    pub cover_path: Option<String>,
    pub hero_path: Option<String>,
    pub header_path: Option<String>,
    pub cover_width: Option<u32>,
    pub cover_height: Option<u32>,
    pub source: String,
    pub from_cache: bool,
}

pub fn covers_cache_dir() -> PathBuf {
    resolve_data_dir().join("cache").join("covers")
}

fn cache_index_path() -> PathBuf {
    covers_cache_dir().join("index.json")
}

pub fn load_cache_index() -> CoverCacheIndex {
    let path = cache_index_path();
    if !path.exists() {
        return CoverCacheIndex {
            version: 1,
            entries: HashMap::new(),
        };
    }
    fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<CoverCacheIndex>(raw.trim_start_matches('\u{FEFF}')).ok())
        .unwrap_or_else(|| CoverCacheIndex {
            version: 1,
            entries: HashMap::new(),
        })
}

pub fn save_cache_index(index: &CoverCacheIndex) -> Result<(), String> {
    let dir = covers_cache_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Falha ao criar cache de capas: {}", e))?;
    let final_path = cache_index_path();
    let tmp_path = dir.join("index.json.tmp");
    let bytes = serde_json::to_vec(index)
        .map_err(|e| format!("Falha ao serializar índice de cache: {}", e))?;
    fs::write(&tmp_path, &bytes)
        .map_err(|e| format!("Falha ao gravar índice de cache: {}", e))?;
    if fs::rename(&tmp_path, &final_path).is_err() {
        fs::copy(&tmp_path, &final_path)
            .map_err(|e| format!("Falha ao substituir índice de cache: {}", e))?;
        let _ = fs::remove_file(&tmp_path);
    }
    Ok(())
}

pub fn sanitize_slug(raw: &str) -> String {
    let mut s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    while s.contains("__") {
        s = s.replace("__", "_");
    }
    let trimmed = s.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "game".to_string()
    } else if trimmed.len() > 64 {
        trimmed[..64].to_string()
    } else {
        trimmed
    }
}

/// Normalize well-known PC game title shorthands without inventing fake matches.
pub fn normalize_search_query(raw_title: &str) -> String {
    let mut s = raw_title
        .replace('™', " ")
        .replace('®', " ")
        .replace('©', " ");

    // Strip bracketed/parenthetical tags like [PC], (2025)
    while let (Some(a), Some(b)) = (s.find('['), s.find(']')) {
        if b > a {
            s.replace_range(a..=b, " ");
        } else {
            break;
        }
    }

    let cleaned = s
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string();

    let lower = cleaned.to_ascii_lowercase();
    if lower == "gtav" || lower.starts_with("gtav ") {
        let rest = cleaned[4..].trim();
        return if rest.is_empty() {
            "Grand Theft Auto V".to_string()
        } else {
            format!("Grand Theft Auto V {}", rest)
        };
    }
    if lower == "gta v" || lower.starts_with("gta v ") {
        let rest = cleaned[5..].trim();
        return if rest.is_empty() {
            "Grand Theft Auto V".to_string()
        } else {
            format!("Grand Theft Auto V {}", rest)
        };
    }
    if lower == "rdr2" {
        return "Red Dead Redemption 2".to_string();
    }
    if lower == "cs2" {
        return "Counter-Strike 2".to_string();
    }

    cleaned
}

fn tokenize_title(s: &str) -> Vec<String> {
    let normalized = normalize_search_query(s).to_ascii_lowercase();
    normalized
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|tok| !tok.is_empty())
        .map(|tok| tok.to_string())
        .collect()
}

/// Strict similarity score in [0.0, 1.0]. Never approves unrelated titles.
pub fn title_match_score(query: &str, candidate: &str) -> f64 {
    let q_tokens = tokenize_title(query);
    let c_tokens = tokenize_title(candidate);
    if q_tokens.is_empty() || c_tokens.is_empty() {
        return 0.0;
    }

    let q_joined = q_tokens.join(" ");
    let c_joined = c_tokens.join(" ");
    if q_joined == c_joined {
        return 1.0;
    }

    let q_set: HashSet<&str> = q_tokens.iter().map(|s| s.as_str()).collect();
    let c_set: HashSet<&str> = c_tokens.iter().map(|s| s.as_str()).collect();

    // Reject DLC/pack/bundle/spinoff candidates if the query itself did not ask for those words
    for extra in c_set.difference(&q_set) {
        if NOISE_EDITION_TOKENS.contains(extra) {
            return 0.0;
        }
    }

    let inter = q_set.intersection(&c_set).count() as f64;
    if inter == 0.0 {
        return 0.0;
    }

    let q_coverage = inter / q_set.len() as f64;
    let c_coverage = inter / c_set.len() as f64;

    // Require high query coverage so random games sharing 1 word never match
    if q_coverage < 0.75 {
        return 0.0;
    }

    // Harmonic mean (F1) with gentle bonus when candidate starts with exact query
    let mut score = (2.0 * q_coverage * c_coverage) / (q_coverage + c_coverage);
    if c_joined.starts_with(&q_joined) && c_tokens.len() <= q_tokens.len() + 2 {
        score = (score + 0.08).min(0.98);
    }
    score
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageTier {
    Full,
    Card,
    Thumb,
}

impl ImageTier {
    pub fn tag(self) -> &'static str {
        match self {
            ImageTier::Full => "full",
            ImageTier::Card => "card",
            ImageTier::Thumb => "thumb",
        }
    }
}

fn fnv1a_hex(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", h)
}

fn variant_cache_path(src_path: &Path, src_len: u64, mtime_secs: u64, tier: ImageTier) -> Option<PathBuf> {
    let subdir = match tier {
        ImageTier::Card => "cards",
        ImageTier::Thumb => "thumbs",
        ImageTier::Full => return None,
    };
    let out_dir = resolve_data_dir().join("cache").join(subdir);
    let key_hash = fnv1a_hex(&format!(
        "{}|{}|{}|{}",
        tier.tag(),
        src_path.to_string_lossy().to_ascii_lowercase(),
        src_len,
        mtime_secs
    ));
    Some(out_dir.join(format!("{}.jpg", key_hash)))
}

fn encode_resized_tier(img: &DynamicImage, tier: ImageTier) -> Option<Vec<u8>> {
    let (max_w, max_h, filter, quality) = match tier {
        ImageTier::Card => (520u32, 780u32, FilterType::Lanczos3, 92u8),
        ImageTier::Thumb => (160u32, 240u32, FilterType::Triangle, 88u8),
        ImageTier::Full => return None,
    };
    if img.width() <= max_w && img.height() <= max_h {
        return None;
    }
    let resized = img.resize(max_w, max_h, filter);
    let rgb = resized.to_rgb8();
    let mut out = Cursor::new(Vec::with_capacity(if tier == ImageTier::Card {
        48 * 1024
    } else {
        12 * 1024
    }));
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    enc.encode_image(&rgb).ok()?;
    Some(out.into_inner())
}

/// Pre-generate both `cards/` (520x780 Lanczos3) and `thumbs/` (160x240) directly from an already-decoded
/// image buffer so zero extra decode occurs and first view of Library/Installed is instant.
pub fn prewarm_variants_from_image(src_path: &Path, decoded: &DynamicImage) {
    let Ok(meta) = fs::metadata(src_path) else {
        return;
    };
    let src_len = meta.len();
    let mtime_secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    for tier in [ImageTier::Card, ImageTier::Thumb] {
        if let Some(out_path) = variant_cache_path(src_path, src_len, mtime_secs, tier) {
            if out_path.exists() {
                continue;
            }
            if let Some(bytes) = encode_resized_tier(decoded, tier) {
                if let Some(parent) = out_path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::write(&out_path, &bytes);
            }
        }
    }
}

/// Background pre-warmer for existing cached covers that don't yet have `cards/` or `thumbs/` variants.
/// Instant no-op when variants already exist on disk.
pub fn prewarm_missing_variants_for_paths(cover_paths: Vec<String>) {
    for raw_path in cover_paths {
        let path = Path::new(&raw_path);
        let Ok(meta) = fs::metadata(path) else {
            continue;
        };
        let src_len = meta.len();
        if src_len == 0 || src_len > 20 * 1024 * 1024 {
            continue;
        }
        let mtime_secs = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let card_missing = variant_cache_path(path, src_len, mtime_secs, ImageTier::Card)
            .map(|p| !p.exists())
            .unwrap_or(false);
        let thumb_missing = variant_cache_path(path, src_len, mtime_secs, ImageTier::Thumb)
            .map(|p| !p.exists())
            .unwrap_or(false);

        if !card_missing && !thumb_missing {
            continue;
        }

        if let Ok(bytes) = fs::read(path) {
            if let Ok(decoded) = image::load_from_memory(&bytes) {
                prewarm_variants_from_image(path, &decoded);
            }
        }
    }
}

/// Load or build a retina-sharp derived cover variant cached on disk:
/// - `Card`: max 520x780 Lanczos3 (2x HiDPI crisp for 145..240px cards; cuts GPU texture RAM by ~87%)
/// - `Thumb`: max 160x240 Triangle (2.5x HiDPI crisp for 60x60 list thumbs)
/// Full-resolution HD originals (`Full`) are ALWAYS preserved untouched for Hero banners & Headers.
pub fn load_or_build_resized_variant(
    src_path: &Path,
    src_len: u64,
    mtime_secs: u64,
    tier: ImageTier,
) -> Option<(&'static str, Vec<u8>)> {
    let out_path = variant_cache_path(src_path, src_len, mtime_secs, tier)?;

    if let Ok(cached) = fs::read(&out_path) {
        if !cached.is_empty() {
            return Some(("image/jpeg", cached));
        }
    }

    let raw = fs::read(src_path).ok()?;
    if raw.len() > 20 * 1024 * 1024 {
        return None;
    }

    let img = image::load_from_memory(&raw).ok()?;
    if let Some(bytes) = encode_resized_tier(&img, tier) {
        if let Some(parent) = out_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&out_path, &bytes);
        return Some(("image/jpeg", bytes));
    }

    // Already within target dimensions -> return original bytes untouched
    let ext = src_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        _ => "image/jpeg",
    };
    Some((mime, raw))
}

/// Validate a portrait cover and return its decoded `DynamicImage` to avoid decoding twice.
fn validate_portrait_image_decoded(bytes: &[u8]) -> Result<(u32, u32, &'static str, DynamicImage), String> {
    if bytes.len() < 4096 {
        return Err("Arquivo de imagem muito pequeno ou inválido.".to_string());
    }
    if bytes.len() > 15 * 1024 * 1024 {
        return Err("Imagem excede 15 MB.".to_string());
    }

    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| format!("Formato de imagem inválido: {}", e))?;

    let format = reader
        .format()
        .ok_or_else(|| "Formato de imagem não reconhecido.".to_string())?;
    let ext = match format {
        image::ImageFormat::Jpeg => "jpg",
        image::ImageFormat::Png => "png",
        image::ImageFormat::WebP => "webp",
        _ => return Err("Formato não suportado para capa.".to_string()),
    };

    let (w, h) = reader
        .into_dimensions()
        .map_err(|e| format!("Falha ao ler dimensões da imagem: {}", e))?;

    if w < MIN_COVER_WIDTH || h < MIN_COVER_HEIGHT {
        return Err(format!(
            "Resolução insuficiente ({}x{}; mínimo {}x{}).",
            w, h, MIN_COVER_WIDTH, MIN_COVER_HEIGHT
        ));
    }

    let ratio = w as f64 / h as f64;
    if !(0.50..=0.84).contains(&ratio) {
        return Err(format!(
            "Proporção fora do padrão retrato ({}x{}, razão {:.2}).",
            w, h, ratio
        ));
    }

    // Full decode check to ensure bytes are not truncated/corrupted
    let decoded = image::load_from_memory(bytes)
        .map_err(|e| format!("Imagem corrompida ou truncada: {}", e))?;

    Ok((w, h, ext, decoded))
}

/// Check if an image buffer is a valid, high-resolution portrait cover (>= 600x900, non-distorted aspect).
pub fn validate_portrait_image(bytes: &[u8]) -> Result<(u32, u32, &'static str), String> {
    let (w, h, ext, _) = validate_portrait_image_decoded(bytes)?;
    Ok((w, h, ext))
}

/// Validate a hero banner image (landscape >= 1200x400).
pub fn validate_hero_image(bytes: &[u8]) -> Result<(u32, u32, &'static str), String> {
    if bytes.len() < 4096 || bytes.len() > 20 * 1024 * 1024 {
        return Err("Banner hero inválido.".to_string());
    }
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| format!("Formato inválido: {}", e))?;
    let ext = match reader.format() {
        Some(image::ImageFormat::Jpeg) => "jpg",
        Some(image::ImageFormat::Png) => "png",
        Some(image::ImageFormat::WebP) => "webp",
        _ => return Err("Formato não suportado.".to_string()),
    };
    let (w, h) = reader
        .into_dimensions()
        .map_err(|e| format!("Erro de dimensões: {}", e))?;
    if w < MIN_HERO_WIDTH || h < MIN_HERO_HEIGHT || w <= h {
        return Err(format!("Resolução hero insuficiente ({}x{}).", w, h));
    }
    Ok((w, h, ext))
}

/// Determine whether a game needs an online high-resolution cover fetch or upgrade.
pub fn game_needs_cover_resolution(game: &Game, force: bool) -> bool {
    if game.manual_cover && !force {
        return false;
    }
    if force {
        return true;
    }

    let Some(ref cover_path) = game.cover_path else {
        return true;
    };
    if cover_path.is_empty() || !Path::new(cover_path).exists() {
        return true;
    }

    let dims = game
        .cover_width
        .zip(game.cover_height)
        .or_else(|| inspect_image_dimensions(cover_path));

    match dims {
        Some((w, h)) => {
            let ratio = w as f64 / h.max(1) as f64;
            // Needs replacement if below 600x900 or non-portrait (e.g., square StoreLogo.png)
            if w < MIN_COVER_WIDTH || h < MIN_COVER_HEIGHT || !(0.50..=0.84).contains(&ratio) {
                return true;
            }
            // Upgrade local 600x900 Steam cover only if not yet checked/cached in index.json
            if w < PREFERRED_COVER_WIDTH && game.cover_source.as_deref() == Some("Steam Local") {
                return true;
            }
            false
        }
        None => true,
    }
}

fn build_http_client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(9))
        .connect_timeout(Duration::from_secs(5))
        .pool_max_idle_per_host(4)
        .user_agent(format!(
            "NexusGameHub/{} (Windows Desktop Library; +https://github.com/nexora-sudo/Nexus-Launcher)",
            crate::updater::CURRENT_VERSION
        ))
        .build()
        .map_err(|e| format!("Erro ao criar cliente HTTP: {}", e))
}

fn download_bytes(client: &Client, url: &str) -> Result<Vec<u8>, String> {
    let full_url = if url.starts_with("//") {
        format!("https:{}", url)
    } else {
        url.to_string()
    };
    let resp = client
        .get(&full_url)
        .send()
        .map_err(|e| format!("Falha de rede ao baixar {}: {}", full_url, e))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {} para {}", resp.status(), full_url));
    }
    resp.bytes()
        .map(|b| b.to_vec())
        .map_err(|e| format!("Erro ao ler resposta HTTP: {}", e))
}

#[derive(Debug, Clone)]
struct CandidateArt {
    cover_urls: Vec<String>,
    hero_urls: Vec<String>,
    header_urls: Vec<String>,
    source_name: String,
    score: f64,
}

/// Source 1: Official Steam IStoreBrowseService/GetItems/v1 for exact hashed 2x/1x CDN URLs.
fn fetch_steam_assets_for_appid(client: &Client, appid: &str, match_score: f64) -> Option<CandidateArt> {
    let id_num: u64 = appid.parse().ok()?;
    let input_json = format!(
        r#"{{"ids":[{{"appid":{}}}],"context":{{"country_code":"US"}},"data_request":{{"include_assets":true}}}}"#,
        id_num
    );
    let url = format!(
        "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}",
        urlencoding::encode(&input_json)
    );

    let mut cover_urls = Vec::new();
    let mut hero_urls = Vec::new();
    let mut header_urls = Vec::new();

    if let Ok(resp) = client.get(&url).send() {
        if resp.status().is_success() {
            if let Ok(json) = resp.json::<serde_json::Value>() {
                if let Some(assets) = json
                    .pointer("/response/store_items/0/assets")
                    .and_then(|v| v.as_object())
                {
                    let fmt = assets
                        .get("asset_url_format")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let make_url = |key: &str| -> Option<String> {
                        let file = assets.get(key)?.as_str()?;
                        if file.is_empty() {
                            return None;
                        }
                        if fmt.contains("${FILENAME}") {
                            Some(format!(
                                "https://shared.fastly.steamstatic.com/store_item_assets/{}",
                                fmt.replace("${FILENAME}", file)
                            ))
                        } else {
                            Some(format!(
                                "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{}/{}",
                                id_num, file
                            ))
                        }
                    };

                    if let Some(u) = make_url("library_capsule_2x") {
                        cover_urls.push(u);
                    }
                    if let Some(u) = make_url("library_capsule") {
                        cover_urls.push(u);
                    }
                    if let Some(u) = make_url("library_hero_2x") {
                        hero_urls.push(u);
                    }
                    if let Some(u) = make_url("library_hero") {
                        hero_urls.push(u);
                    }
                    if let Some(u) = make_url("header_2x") {
                        header_urls.push(u);
                    }
                    if let Some(u) = make_url("header") {
                        header_urls.push(u);
                    }
                }
            }
        }
    }

    // Standard Steam CDN fallbacks
    cover_urls.push(format!(
        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{}/library_600x900_2x.jpg",
        id_num
    ));
    cover_urls.push(format!(
        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{}/library_600x900.jpg",
        id_num
    ));
    hero_urls.push(format!(
        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{}/library_hero_2x.jpg",
        id_num
    ));
    hero_urls.push(format!(
        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{}/library_hero.jpg",
        id_num
    ));

    Some(CandidateArt {
        cover_urls,
        hero_urls,
        header_urls,
        source_name: "Steam Store CDN".to_string(),
        score: match_score,
    })
}

fn search_steam_store(client: &Client, title: &str) -> Option<CandidateArt> {
    let query = normalize_search_query(title);
    let url = format!(
        "https://store.steampowered.com/api/storesearch/?term={}&l=english&cc=US",
        urlencoding::encode(&query)
    );

    let resp = client.get(&url).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: serde_json::Value = resp.json().ok()?;
    let items = json.get("items")?.as_array()?;

    let mut best: Option<(f64, String)> = None;
    for item in items.iter().take(8) {
        let name = match item.get("name").and_then(|v| v.as_str()) {
            Some(n) => n,
            None => continue,
        };
        let id = match item.get("id").and_then(|v| v.as_u64()) {
            Some(id) => id.to_string(),
            None => continue,
        };
        let score = title_match_score(&query, name);
        if score >= 0.78 {
            if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
                best = Some((score, id));
            }
        }
    }

    let (score, appid) = best?;
    fetch_steam_assets_for_appid(client, &appid, score)
}

/// Source 2: Official Microsoft Store DisplayCatalog v7 API (high-res 1440x2160 Posters & 1920x1080 Heroes).
fn search_microsoft_catalog(client: &Client, title: &str) -> Option<CandidateArt> {
    let query = normalize_search_query(title);
    let url = format!(
        "https://displaycatalog.mp.microsoft.com/v7.0/productFamilies/Games/products?query={}&market=US&languages=en-US&top=10",
        urlencoding::encode(&query)
    );

    let resp = client.get(&url).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: serde_json::Value = resp.json().ok()?;
    let products = json.get("Products")?.as_array()?;

    let mut best_match: Option<CandidateArt> = None;

    for product in products {
        let lp = match product
            .get("LocalizedProperties")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
        {
            Some(l) => l,
            None => continue,
        };

        let prod_title = match lp.get("ProductTitle").and_then(|v| v.as_str()) {
            Some(t) => t,
            None => continue,
        };

        let score = title_match_score(&query, prod_title);
        if score < 0.78 {
            continue;
        }

        let images = match lp.get("Images").and_then(|v| v.as_array()) {
            Some(arr) => arr,
            None => continue,
        };

        let mut posters: Vec<(u32, String)> = Vec::new();
        let mut heroes: Vec<(u32, String)> = Vec::new();

        for img in images {
            let purpose = img.get("ImagePurpose").and_then(|v| v.as_str()).unwrap_or("");
            let w = img.get("Width").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let h = img.get("Height").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let uri = match img.get("Uri").and_then(|v| v.as_str()) {
                Some(u) if !u.is_empty() => u.to_string(),
                _ => continue,
            };

            if (purpose == "Poster" || purpose == "BrandedKeyArt") && w >= MIN_COVER_WIDTH && h >= MIN_COVER_HEIGHT {
                let ratio = w as f64 / h.max(1) as f64;
                if (0.50..=0.84).contains(&ratio) {
                    posters.push((w * h, uri));
                }
            } else if (purpose == "SuperHeroArt" || purpose == "TitledHeroArt") && w >= MIN_HERO_WIDTH && h >= MIN_HERO_HEIGHT {
                heroes.push((w * h, uri));
            }
        }

        if posters.is_empty() {
            continue;
        }

        // Highest resolution first (prefers 1440x2160 over 720x1080)
        posters.sort_by(|a, b| b.0.cmp(&a.0));
        heroes.sort_by(|a, b| b.0.cmp(&a.0));

        let cand = CandidateArt {
            cover_urls: posters.into_iter().map(|(_, u)| u).collect(),
            hero_urls: heroes.into_iter().map(|(_, u)| u).collect(),
            header_urls: Vec::new(),
            source_name: "Microsoft Store".to_string(),
            score,
        };

        let replace = match &best_match {
            None => true,
            Some(prev) => cand.score > prev.score,
        };
        if replace {
            best_match = Some(cand);
        }
    }

    best_match
}

/// Source 3 (Optional): SteamGridDB API v2 using user's own local API key (never hardcoded or sent to frontend).
fn search_steamgriddb(client: &Client, title: &str, api_key: &str) -> Option<CandidateArt> {
    let key = api_key.trim();
    if key.is_empty() {
        return None;
    }
    let query = normalize_search_query(title);
    let search_url = format!(
        "https://www.steamgriddb.com/api/v2/search/autocomplete/{}",
        urlencoding::encode(&query)
    );

    let resp = client
        .get(&search_url)
        .header("Authorization", format!("Bearer {}", key))
        .send()
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: serde_json::Value = resp.json().ok()?;
    let results = json.get("data")?.as_array()?;

    let mut best: Option<(f64, u64)> = None;
    for r in results.iter().take(6) {
        let name = match r.get("name").and_then(|v| v.as_str()) {
            Some(n) => n,
            None => continue,
        };
        let id = match r.get("id").and_then(|v| v.as_u64()) {
            Some(i) => i,
            None => continue,
        };
        let score = title_match_score(&query, name);
        if score >= 0.78 && best.as_ref().map(|b| score > b.0).unwrap_or(true) {
            best = Some((score, id));
        }
    }

    let (score, sgdb_id) = best?;
    let grids_url = format!(
        "https://www.steamgriddb.com/api/v2/grids/game/{}?dimensions=1000x1500,600x900&types=static",
        sgdb_id
    );
    let gresp = client
        .get(&grids_url)
        .header("Authorization", format!("Bearer {}", key))
        .send()
        .ok()?;
    if !gresp.status().is_success() {
        return None;
    }
    let gjson: serde_json::Value = gresp.json().ok()?;
    let grids = gjson.get("data")?.as_array()?;

    let mut urls: Vec<(u32, String)> = grids
        .iter()
        .filter_map(|g| {
            let u = g.get("url")?.as_str()?.to_string();
            let w = g.get("width").and_then(|v| v.as_u64()).unwrap_or(600) as u32;
            let h = g.get("height").and_then(|v| v.as_u64()).unwrap_or(900) as u32;
            if w >= MIN_COVER_WIDTH && h >= MIN_COVER_HEIGHT {
                Some((w * h, u))
            } else {
                None
            }
        })
        .collect();
    urls.sort_by(|a, b| b.0.cmp(&a.0));

    if urls.is_empty() {
        return None;
    }

    Some(CandidateArt {
        cover_urls: urls.into_iter().take(4).map(|(_, u)| u).collect(),
        hero_urls: Vec::new(),
        header_urls: Vec::new(),
        source_name: "SteamGridDB".to_string(),
        score,
    })
}

fn cache_entry_is_fresh(entry: &CoverCacheEntry) -> bool {
    let parsed = DateTime::parse_from_rfc3339(&entry.fetched_at)
        .map(|dt| dt.with_timezone(&Utc))
        .ok();
    let Some(ts) = parsed else {
        return false;
    };
    let age = Utc::now().signed_duration_since(ts);
    match entry.status.as_str() {
        "ok" => true,
        "not_found" => age < ChronoDuration::days(7),
        "error" => age < ChronoDuration::hours(1),
        _ => false,
    }
}

/// Resolve and cache high-resolution cover & hero artwork for one game.
pub fn resolve_cover_for_game(
    game: &Game,
    steamgriddb_api_key: Option<&str>,
    force: bool,
) -> Result<Option<ResolvedCover>, String> {
    if game.manual_cover && !force {
        return Ok(None);
    }

    let cache_dir = covers_cache_dir();
    fs::create_dir_all(&cache_dir).map_err(|e| format!("Falha ao preparar cache: {}", e))?;
    let mut index = load_cache_index();
    let mut client_opt: Option<Client> = None;
    let mut index_dirty = false;

    let res = resolve_cover_with_context(
        game,
        steamgriddb_api_key,
        force,
        &cache_dir,
        &mut index,
        &mut index_dirty,
        &mut client_opt,
    );

    if index_dirty {
        let _ = save_cache_index(&index);
    }
    res
}

fn resolve_cover_with_context(
    game: &Game,
    steamgriddb_api_key: Option<&str>,
    force: bool,
    cache_dir: &Path,
    index: &mut CoverCacheIndex,
    index_dirty: &mut bool,
    client_slot: &mut Option<Client>,
) -> Result<Option<ResolvedCover>, String> {
    if game.manual_cover && !force {
        return Ok(None);
    }

    // 1. Check existing disk cache first (unless forced)
    if !force {
        if let Some(entry) = index.entries.get(&game.id) {
            if entry.status == "ok" {
                if let Some(ref cover_file) = entry.cover_file {
                    let cover_full = cache_dir.join(cover_file);
                    if cover_full.exists() {
                        let hero_full = entry
                            .hero_file
                            .as_ref()
                            .map(|f| cache_dir.join(f))
                            .filter(|p| p.exists());
                        let header_full = entry
                            .header_file
                            .as_ref()
                            .map(|f| cache_dir.join(f))
                            .filter(|p| p.exists());
                        return Ok(Some(ResolvedCover {
                            cover_path: Some(normalize_path(&cover_full)),
                            hero_path: hero_full.map(|p| normalize_path(&p)),
                            header_path: header_full.map(|p| normalize_path(&p)),
                            cover_width: entry.cover_width,
                            cover_height: entry.cover_height,
                            source: entry.source.clone(),
                            from_cache: true,
                        }));
                    }
                }
            } else if cache_entry_is_fresh(entry) {
                return Ok(None);
            }
        }
    }

    if client_slot.is_none() {
        *client_slot = Some(build_http_client()?);
    }
    let client = client_slot.as_ref().unwrap();

    // 2. Gather official high-resolution candidates in priority order
    // Prefer >= 1000x1500 (e.g. Microsoft Store 1440x2160) while keeping Steam CDN 600x900+ as primary PC catalog
    let mut candidates: Vec<CandidateArt> = Vec::new();
    let mut best_cover: Option<(Vec<u8>, u32, u32, &'static str, DynamicImage, CandidateArt)> = None;

    if let Some(cand) = search_microsoft_catalog(client, &game.title) {
        // Fast path: if Microsoft Store already gives an exact/strong match, validate immediately
        // to avoid an unnecessary second API round-trip when a >=1000x1500 poster succeeds.
        if cand.score >= 0.88 {
            for url in &cand.cover_urls {
                if let Ok(bytes) = download_bytes(client, url) {
                    if let Ok((w, h, ext, decoded)) = validate_portrait_image_decoded(&bytes) {
                        let is_preferred = w >= PREFERRED_COVER_WIDTH && h >= PREFERRED_COVER_HEIGHT;
                        let better = match &best_cover {
                            None => true,
                            Some((_, cw, ch, _, _, _)) => {
                                (w as u64 * h as u64) > (*cw as u64 * *ch as u64)
                            }
                        };
                        if better {
                            best_cover = Some((bytes, w, h, ext, decoded, cand.clone()));
                        }
                        if is_preferred {
                            break;
                        }
                    }
                }
            }
        } else {
            candidates.push(cand);
        }
    }

    let got_preferred = best_cover
        .as_ref()
        .map(|(_, w, h, _, _, _)| *w >= PREFERRED_COVER_WIDTH && *h >= PREFERRED_COVER_HEIGHT)
        .unwrap_or(false);

    if !got_preferred {
        if game.source == GameSource::Steam {
            if let Some(ref appid) = game.source_id {
                if let Some(cand) = fetch_steam_assets_for_appid(client, appid, 1.0) {
                    candidates.push(cand);
                }
            }
        } else if let Some(cand) = search_steam_store(client, &game.title) {
            candidates.push(cand);
        }

        if candidates.is_empty() && best_cover.is_none() {
            if let Some(key) = steamgriddb_api_key {
                if let Some(cand) = search_steamgriddb(client, &game.title, key) {
                    candidates.push(cand);
                }
            }
        }

        // Order remaining candidates by highest title score
        candidates.sort_by(|a, b| {
            let a_hi_res = a.source_name == "Microsoft Store" && a.score >= 0.88;
            let b_hi_res = b.source_name == "Microsoft Store" && b.score >= 0.88;
            b_hi_res
                .cmp(&a_hi_res)
                .then_with(|| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal))
        });

        // 3. Download and strictly validate pixel dimensions & integrity (>= 600x900, preferring >= 1000x1500)
        for cand in candidates {
            for url in &cand.cover_urls {
                if let Ok(bytes) = download_bytes(client, url) {
                    if let Ok((w, h, ext, decoded)) = validate_portrait_image_decoded(&bytes) {
                        let is_preferred =
                            w >= PREFERRED_COVER_WIDTH && h >= PREFERRED_COVER_HEIGHT;
                        let better_than_current = match &best_cover {
                            None => true,
                            Some((_, cw, ch, _, _, _)) => {
                                (w as u64 * h as u64) > (*cw as u64 * *ch as u64)
                            }
                        };
                        if better_than_current {
                            best_cover = Some((bytes, w, h, ext, decoded, cand.clone()));
                        }
                        if is_preferred {
                            break; // Found >= 1000x1500 official poster!
                        }
                    }
                }
            }
            if let Some((_, w, h, _, _, _)) = &best_cover {
                if *w >= PREFERRED_COVER_WIDTH && *h >= PREFERRED_COVER_HEIGHT {
                    break;
                }
            }
        }
    }

    let slug = sanitize_slug(&game.id);

    if let Some((cover_bytes, w, h, ext, decoded_cover, cand)) = best_cover {
        let cover_filename = format!("{}_cover.{}", slug, ext);
        let cover_dest = cache_dir.join(&cover_filename);
        fs::write(&cover_dest, &cover_bytes)
            .map_err(|e| format!("Falha ao salvar capa em cache: {}", e))?;
        // Immediately pre-generate retina card & list thumb variants using the already-decoded image
        prewarm_variants_from_image(&cover_dest, &decoded_cover);

        // Optional hero upgrade if game currently has no hero banner or is non-Steam
        let mut hero_filename: Option<String> = None;
        let needs_hero = game
            .hero_path
            .as_deref()
            .map(|p| !Path::new(p).exists())
            .unwrap_or(true)
            || game.source != GameSource::Steam;
        if needs_hero {
            for hurl in &cand.hero_urls {
                if let Ok(hbytes) = download_bytes(client, hurl) {
                    if let Ok((_, _, hext)) = validate_hero_image(&hbytes) {
                        let hfile = format!("{}_hero.{}", slug, hext);
                        if fs::write(cache_dir.join(&hfile), &hbytes).is_ok() {
                            hero_filename = Some(hfile);
                            break;
                        }
                    }
                }
            }
        }

        // Optional landscape header download for non-Steam Continue Playing cards
        let mut header_filename: Option<String> = None;
        if game.header_path.is_none() {
            for hdr_url in &cand.header_urls {
                if let Ok(hbytes) = download_bytes(client, hdr_url) {
                    if let Ok(reader) = ImageReader::new(Cursor::new(&hbytes)).with_guessed_format()
                    {
                        let hext = match reader.format() {
                            Some(image::ImageFormat::Png) => "png",
                            Some(image::ImageFormat::WebP) => "webp",
                            _ => "jpg",
                        };
                        if let Ok((hw, hh)) = reader.into_dimensions() {
                            if hw >= 460 && hh >= 200 && hw > hh {
                                let fname = format!("{}_header.{}", slug, hext);
                                if fs::write(cache_dir.join(&fname), &hbytes).is_ok() {
                                    header_filename = Some(fname);
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }

        let source_label = format!("{} ({}×{})", cand.source_name, w, h);

        let entry = CoverCacheEntry {
            cover_file: Some(cover_filename),
            hero_file: hero_filename.clone(),
            header_file: header_filename.clone(),
            cover_width: Some(w),
            cover_height: Some(h),
            source: source_label.clone(),
            fetched_at: Utc::now().to_rfc3339(),
            status: "ok".to_string(),
        };
        index.entries.insert(game.id.clone(), entry);
        *index_dirty = true;

        return Ok(Some(ResolvedCover {
            cover_path: Some(normalize_path(&cover_dest)),
            hero_path: hero_filename.map(|f| normalize_path(&cache_dir.join(f))),
            header_path: header_filename.map(|f| normalize_path(&cache_dir.join(f))),
            cover_width: Some(w),
            cover_height: Some(h),
            source: source_label,
            from_cache: false,
        }));
    }

    // Record negative cache result so we don't repeatedly hammer APIs for custom/unknown executables
    index.entries.insert(
        game.id.clone(),
        CoverCacheEntry {
            cover_file: None,
            hero_file: None,
            header_file: None,
            cover_width: None,
            cover_height: None,
            source: "Não encontrada".to_string(),
            fetched_at: Utc::now().to_rfc3339(),
            status: "not_found".to_string(),
        },
    );
    *index_dirty = true;

    Ok(None)
}

/// Apply a resolved cover to a Game struct safely (never downgrading a better local cover).
pub fn apply_resolved_cover(game: &mut Game, resolved: &ResolvedCover) {
    if let Some(ref cpath) = resolved.cover_path {
        game.cover_path = Some(cpath.clone());
        game.cover_width = resolved.cover_width;
        game.cover_height = resolved.cover_height;
        game.cover_source = Some(resolved.source.clone());
    }
    if let Some(ref hpath) = resolved.hero_path {
        if game.hero_path.is_none() || game.source != GameSource::Steam {
            game.hero_path = Some(hpath.clone());
        }
    }
    if let Some(ref hdr) = resolved.header_path {
        if game.header_path.is_none() {
            game.header_path = Some(hdr.clone());
        }
    }
}

/// Validate and copy a user-selected manual cover image into persistent local cache.
pub fn store_manual_cover(
    game_id: &str,
    source_image_path: &str,
) -> Result<(String, u32, u32), String> {
    let src = Path::new(source_image_path);
    if !src.exists() || !src.is_file() {
        return Err(format!("Imagem não encontrada: {}", source_image_path));
    }

    let bytes = fs::read(src).map_err(|e| format!("Falha ao ler imagem selecionada: {}", e))?;
    if bytes.len() > 20 * 1024 * 1024 {
        return Err("A imagem selecionada excede o limite de 20 MB.".to_string());
    }

    let reader = ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|e| format!("Arquivo de imagem inválido: {}", e))?;
    let ext = match reader.format() {
        Some(image::ImageFormat::Jpeg) => "jpg",
        Some(image::ImageFormat::Png) => "png",
        Some(image::ImageFormat::WebP) => "webp",
        Some(image::ImageFormat::Bmp) => "bmp",
        _ => return Err("Use uma imagem válida nos formatos PNG, JPG, WEBP ou BMP.".to_string()),
    };

    let (w, h) = reader
        .into_dimensions()
        .map_err(|e| format!("Não foi possível ler as dimensões da imagem: {}", e))?;
    if w < 128 || h < 128 {
        return Err(format!(
            "Imagem muito pequena ({}×{}). Escolha uma capa mais nítida (recomendado ≥ 600×900).",
            w, h
        ));
    }

    // Verify full image decode so corrupt files are rejected upfront, and reuse it to pre-generate card/thumb caches
    let decoded = image::load_from_memory(&bytes)
        .map_err(|e| format!("Imagem corrompida ou ilegível: {}", e))?;

    let cache_dir = covers_cache_dir();
    fs::create_dir_all(&cache_dir).map_err(|e| format!("Falha ao criar pasta de capas: {}", e))?;

    let slug = sanitize_slug(game_id);
    // Clean previous manual covers for this game with other extensions
    for old_ext in &["jpg", "png", "webp", "bmp"] {
        let old = cache_dir.join(format!("manual_{}.{}", slug, old_ext));
        if old.exists() {
            let _ = fs::remove_file(old);
        }
    }

    let dest = cache_dir.join(format!("manual_{}.{}", slug, ext));
    fs::write(&dest, &bytes).map_err(|e| format!("Falha ao salvar capa manual: {}", e))?;
    prewarm_variants_from_image(&dest, &decoded);

    Ok((normalize_path(&dest), w, h))
}

/// Spawn non-blocking background thread to resolve missing/low-res covers and emit live UI events.
pub fn spawn_background_cover_sync(
    bus: EventBus,
    state: Arc<Mutex<AppData>>,
    force: bool,
) -> bool {
    if COVER_SYNC_RUNNING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return false;
    }

    std::thread::spawn(move || {
        let (candidates, api_key) = {
            match state.lock() {
                Ok(guard) => {
                    let list: Vec<Game> = guard
                        .games
                        .iter()
                        .filter(|g| game_needs_cover_resolution(g, force))
                        .cloned()
                        .collect();
                    (list, guard.settings.steamgriddb_api_key.clone())
                }
                Err(_) => (Vec::new(), None),
            }
        };

        let total = candidates.len();
        if total == 0 {
            COVER_SYNC_RUNNING.store(false, Ordering::SeqCst);
            bus.emit(AppEvent::CoverSyncProgress(CoverSyncProgressPayload {
                total: 0,
                completed: 0,
                updated: 0,
                in_progress: false,
            }));
            return;
        }

        bus.emit(AppEvent::CoverSyncProgress(CoverSyncProgressPayload {
            total,
            completed: 0,
            updated: 0,
            in_progress: true,
        }));

        let cache_dir = covers_cache_dir();
        let _ = fs::create_dir_all(&cache_dir);
        let mut index = load_cache_index();
        let mut index_dirty = false;
        let mut library_dirty = false;
        let mut client_slot: Option<Client> = None;

        let mut updated = 0usize;
        for (idx, game) in candidates.iter().enumerate() {
            if let Ok(Some(resolved)) = resolve_cover_with_context(
                game,
                api_key.as_deref(),
                force,
                &cache_dir,
                &mut index,
                &mut index_dirty,
                &mut client_slot,
            ) {
                let payload = {
                    if let Ok(mut guard) = state.lock() {
                        if let Some(target) = guard.games.iter_mut().find(|g| g.id == game.id) {
                            if !target.manual_cover || force {
                                apply_resolved_cover(target, &resolved);
                                library_dirty = true;
                                Some(GameCoverUpdatedPayload {
                                    game_id: target.id.clone(),
                                    cover_path: target.cover_path.clone(),
                                    hero_path: target.hero_path.clone(),
                                    header_path: target.header_path.clone(),
                                    cover_width: target.cover_width,
                                    cover_height: target.cover_height,
                                    cover_source: target.cover_source.clone(),
                                    manual_cover: target.manual_cover,
                                })
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };

                if let Some(p) = payload {
                    updated += 1;
                    bus.emit(AppEvent::CoverUpdated(p));
                }

                // Batch disk writes every 4 updates to avoid rewriting JSON on every single game
                if updated > 0 && updated % 4 == 0 {
                    if index_dirty {
                        let _ = save_cache_index(&index);
                        index_dirty = false;
                    }
                    if library_dirty {
                        if let Ok(guard) = state.lock() {
                            let _ = save_data(&guard);
                        }
                        library_dirty = false;
                    }
                }

                // Polite rate-limit spacing when hitting external network APIs
                if !resolved.from_cache {
                    std::thread::sleep(Duration::from_millis(120));
                }
            }

            bus.emit(AppEvent::CoverSyncProgress(CoverSyncProgressPayload {
                total,
                completed: idx + 1,
                updated,
                in_progress: idx + 1 < total,
            }));
        }

        if index_dirty {
            let _ = save_cache_index(&index);
        }
        if library_dirty {
            if let Ok(guard) = state.lock() {
                let _ = save_data(&guard);
            }
        }

        COVER_SYNC_RUNNING.store(false, Ordering::SeqCst);
    });

    true
}

pub fn get_cache_stats(has_steamgriddb_key: bool) -> CoverCacheStats {
    let dir = covers_cache_dir();
    let mut cached_files = 0usize;
    let mut total_bytes = 0u64;

    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let p = entry.path();
            if p.is_file() && p.file_name().and_then(|n| n.to_str()) != Some("index.json") {
                cached_files += 1;
                if let Ok(meta) = entry.metadata() {
                    total_bytes = total_bytes.saturating_add(meta.len());
                }
            }
        }
    }

    CoverCacheStats {
        cached_files,
        total_bytes,
        cache_dir: normalize_path(&dir),
        has_steamgriddb_key,
    }
}

/// Clear automatically downloaded cover cache files (and derived thumbnails) while preserving user's manual_* covers.
pub fn clear_auto_cache() -> Result<usize, String> {
    let dir = covers_cache_dir();
    let mut removed = 0usize;
    if dir.exists() {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("manual_") {
                    continue;
                }
                if entry.path().is_file() && fs::remove_file(entry.path()).is_ok() {
                    removed += 1;
                }
            }
        }
    }
    let thumbs_dir = resolve_data_dir().join("cache").join("thumbs");
    if thumbs_dir.exists() {
        let _ = fs::remove_dir_all(&thumbs_dir);
    }
    let cards_dir = resolve_data_dir().join("cache").join("cards");
    if cards_dir.exists() {
        let _ = fs::remove_dir_all(&cards_dir);
    }
    Ok(removed)
}
