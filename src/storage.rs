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

    // Transient runtime fields (`is_running`, `current_session_seconds`) are skipped during serialization,
    // avoiding a full deep clone of `AppData` on every save while preserving 100% schema compatibility.
    let bytes = serde_json::to_vec(data)
        .map_err(|e| format!("Falha ao serializar dados: {}", e))?;

    fs::write(&tmp_path, &bytes)
        .map_err(|e| format!("Falha ao gravar arquivo temporário {:?}: {}", tmp_path, e))?;

    // Atomic replacement on Windows
    if fs::rename(&tmp_path, &final_path).is_err() {
        fs::copy(&tmp_path, &final_path)
            .map_err(|e| format!("Falha ao substituir arquivo de dados: {}", e))?;
        let _ = fs::remove_file(&tmp_path);
    }

    Ok(final_path)
}
