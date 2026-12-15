use crate::models::GameSource;
use chrono::{DateTime, Local, Utc};

pub fn format_playtime(seconds: u64) -> String {
    if seconds == 0 {
        return "0 min".to_string();
    }
    let hours = seconds / 3600;
    let mins = (seconds % 3600) / 60;
    let secs = seconds % 60;
    if hours > 0 {
        format!("{} h {:02} min", hours, mins)
    } else if mins > 0 {
        if secs > 0 && mins < 10 {
            format!("{} min {}s", mins, secs)
        } else {
            format!("{} min", mins)
        }
    } else {
        format!("{} seg", secs)
    }
}

pub fn format_session_clock(seconds: u64) -> String {
    let h = seconds / 3600;
    let m = (seconds % 3600) / 60;
    let s = seconds % 60;
    if h > 0 {
        format!("{:02}:{:02}:{:02}", h, m, s)
    } else {
        format!("{:02}:{:02}", m, s)
    }
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0 MB".to_string();
    }
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if gb >= 1000.0 {
        let tb = gb / 1024.0;
        return format!("{} TB", format!("{:.2}", tb).replace('.', ","));
    }
    if gb >= 1.0 {
        return format!("{} GB", format!("{:.1}", gb).replace('.', ","));
    }
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1.0 {
        return format!("{:.0} MB", mb);
    }
    let kb = bytes as f64 / 1024.0;
    format!("{:.0} KB", kb)
}

pub fn source_label(source: &GameSource) -> &'static str {
    match source {
        GameSource::Steam => "Steam",
        GameSource::Xbox => "Xbox / PC",
        GameSource::Epic => "Epic Games",
        GameSource::Gog => "GOG Galaxy",
        GameSource::Ubisoft => "Ubisoft",
        GameSource::Ea => "EA App",
        GameSource::Riot => "Riot Games",
        GameSource::Rockstar => "Rockstar",
        GameSource::LocalFolder => "Pasta Local",
        GameSource::Manual => "Manual",
    }
}

pub fn format_last_played(iso: Option<&str>) -> String {
    let Some(raw) = iso else {
        return "Nunca jogado".to_string();
    };
    let Ok(parsed) = DateTime::parse_from_rfc3339(raw) else {
        return "Recente".to_string();
    };
    let dt_utc = parsed.with_timezone(&Utc);
    let diff = Utc::now().signed_duration_since(dt_utc);
    let diff_min = diff.num_minutes();
    if diff_min < 1 {
        return "Agora mesmo".to_string();
    }
    if diff_min < 60 {
        return format!("Há {} min", diff_min);
    }
    let diff_hours = diff_min / 60;
    if diff_hours < 24 {
        return format!("Há {} h", diff_hours);
    }
    let diff_days = diff_hours / 24;
    if diff_days == 1 {
        return "Ontem".to_string();
    }
    if diff_days < 7 {
        return format!("Há {} dias", diff_days);
    }
    let local_dt = parsed.with_timezone(&Local);
    local_dt.format("%d/%m/%Y").to_string()
}

pub fn format_local_datetime(iso: &str) -> String {
    match DateTime::parse_from_rfc3339(iso) {
        Ok(parsed) => parsed.with_timezone(&Local).format("%d/%m/%Y %H:%M").to_string(),
        Err(_) => iso.to_string(),
    }
}

pub fn initials_from_title(title: &str) -> String {
    let words: Vec<&str> = title.split_whitespace().filter(|w| !w.is_empty()).collect();
    if words.is_empty() {
        return "NX".to_string();
    }
    if words.len() == 1 {
        return words[0].chars().take(2).collect::<String>().to_uppercase();
    }
    let a = words[0].chars().next().unwrap_or('N');
    let b = words[1].chars().next().unwrap_or('X');
    format!("{}{}", a, b).to_uppercase()
}

pub fn filename_stem(full_path: &str) -> String {
    let file = full_path
        .rsplit(|c| c == '\\' || c == '/')
        .next()
        .unwrap_or("");
    match file.rfind('.') {
        Some(idx) if idx > 0 => file[..idx].to_string(),
        _ => file.to_string(),
    }
}

pub fn asset_file_url(path: &str, cache_bust: &str) -> String {
    format!(
        "http://nexus.localhost/file?p={}&v={}",
        urlencoding::encode(path),
        urlencoding::encode(cache_bust)
    )
}

pub fn asset_card_url(path: &str, cache_bust: &str) -> String {
    format!(
        "http://nexus.localhost/file?p={}&v={}&t=card",
        urlencoding::encode(path),
        urlencoding::encode(cache_bust)
    )
}

pub fn asset_thumb_url(path: &str, cache_bust: &str) -> String {
    format!(
        "http://nexus.localhost/file?p={}&v={}&t=thumb",
        urlencoding::encode(path),
        urlencoding::encode(cache_bust)
    )
}

/// Fast case-insensitive substring check where `needle_lower` is already lowercased.
/// Uses zero heap allocations for ASCII strings (99%+ of PC game titles/paths) and
/// falls back to full Unicode lowercasing for non-ASCII characters (e.g., accented Portuguese).
#[inline]
pub fn contains_ignore_case(haystack: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle_lower.is_ascii() {
        let h = haystack.as_bytes();
        let n = needle_lower.as_bytes();
        if n.len() > h.len() {
            return false;
        }
        return h.windows(n.len()).any(|w| {
            w.iter()
                .zip(n.iter())
                .all(|(&a, &b)| a.to_ascii_lowercase() == b)
        });
    }
    haystack.to_lowercase().contains(needle_lower)
}
