use crate::models::AppData;
use std::fs;
use std::path::PathBuf;

pub fn resolve_data_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("NEXUS_DATA_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("NexusGameHub");
    }

    if let Ok(profile) = std::env::var("USERPROFILE") {
        return PathBuf::from(profile)
            .join("AppData")
            .join("Roaming")
            .join("NexusGameHub");
    }

    PathBuf::from(".").join("nexus_data")
}

pub fn data_file_path() -> PathBuf {
    resolve_data_dir().join("library.json")
}

pub fn load_data() -> AppData {
    let path = data_file_path();
    if !path.exists() {
        return AppData::default();
    }

    match fs::read_to_string(&path) {
        Ok(raw) => match serde_json::from_str::<AppData>(raw.trim_start_matches('\u{FEFF}')) {
            Ok(mut parsed) => {
                // Reset transient runtime flags & migrate older v1 settings smoothly
                parsed.settings.interface.sanitize();
                if matches!(parsed.settings.theme.as_str(), "dark" | "light" | "auto")
                    && parsed.version < 2
                {
                    parsed.settings.interface.theme_mode = parsed.settings.theme.clone();
                    parsed.version = 2;
                } else {
                    parsed.settings.theme = parsed.settings.interface.theme_mode.clone();
                }

                for game in &mut parsed.games {
                    game.is_running = false;
                    game.current_session_seconds = 0;
                    if !game.executable_path.is_empty() {
                        game.is_installed = PathBuf::from(&game.executable_path).exists()
                            || (!game.install_dir.is_empty()
                                && PathBuf::from(&game.install_dir).exists());
                    }
                    // Hydrate image dimensions if missing
                    if game.cover_width.is_none() {
                        if let Some(ref cpath) = game.cover_path {
                            if let Some((w, h)) = crate::icon_extract::inspect_image_dimensions(cpath) {
                                game.cover_width = Some(w);
                                game.cover_height = Some(h);
                            }
                        }
                    }
                }
                parsed
            }
            Err(_) => AppData::default(),
        },
        Err(_) => AppData::default(),
    }
}

pub fn save_data(data: &AppData) -> Result<PathBuf, String> {
    let dir = resolve_data_dir();
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Falha ao criar diretório de dados {:?}: {}", dir, e))?;

    let final_path = dir.join("library.json");
    let tmp_path = dir.join("library.json.tmp");

    // Strip transient running state before persisting
    let mut snapshot = data.clone();
    for game in &mut snapshot.games {
        game.is_running = false;
        game.current_session_seconds = 0;
    }

    let json = serde_json::to_string_pretty(&snapshot)
        .map_err(|e| format!("Falha ao serializar dados: {}", e))?;

    fs::write(&tmp_path, json.as_bytes())
        .map_err(|e| format!("Falha ao gravar arquivo temporário {:?}: {}", tmp_path, e))?;

    // Atomic replacement on Windows
    if let Err(_) = fs::rename(&tmp_path, &final_path) {
        fs::copy(&tmp_path, &final_path)
            .map_err(|e| format!("Falha ao substituir arquivo de dados: {}", e))?;
        let _ = fs::remove_file(&tmp_path);
    }

    Ok(final_path)
}
