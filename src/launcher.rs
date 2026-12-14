use crate::icon_extract::extract_exe_icon_data_url;
use crate::models::{AddManualGameInput, Game, GameSource};
use crate::scanner::{compute_dir_size_bytes, extract_drive_letter, normalize_path};
use chrono::Utc;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use uuid::Uuid;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_SZ,
};

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn create_manual_game(input: AddManualGameInput) -> Result<Game, String> {
    let raw_exe = input.executable_path.trim();
    if raw_exe.is_empty() {
        return Err("Selecione um arquivo executável (.exe) válido.".to_string());
    }

    let exe_path = PathBuf::from(raw_exe);
    if !exe_path.exists() || !exe_path.is_file() {
        return Err(format!("Executável não encontrado: {}", raw_exe));
    }

    let ext = exe_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "exe" && ext != "bat" && ext != "cmd" && ext != "lnk" {
        return Err("O arquivo selecionado deve ser um executável (.exe, .bat, .cmd ou .lnk).".to_string());
    }

    let canonical_exe = normalize_path(&exe_path);
    let exe_name = exe_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let title = if input.title.trim().is_empty() {
        exe_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Jogo Manual")
            .to_string()
    } else {
        input.title.trim().to_string()
    };

    let install_dir = exe_path
        .parent()
        .map(normalize_path)
        .unwrap_or_default();

    // Calculate size safely: if executable sits in a giant shared directory like System32/Desktop, use file size only
    let size_bytes = {
        let lower_dir = install_dir.to_ascii_lowercase();
        let is_shared_dir = lower_dir.ends_with("\\windows\\system32")
            || lower_dir.ends_with("\\windows")
            || lower_dir.ends_with("\\desktop")
            || lower_dir.ends_with("\\downloads")
            || lower_dir.len() <= 3;
        if is_shared_dir {
            std::fs::metadata(&exe_path).map(|m| m.len()).unwrap_or(0)
        } else {
            compute_dir_size_bytes(Path::new(&install_dir))
        }
    };

    let cover_path = input
        .cover_path
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty() && Path::new(p).exists());

    let manual_cover = cover_path.is_some();
    let cover_dims = cover_path
        .as_deref()
        .and_then(crate::icon_extract::inspect_image_dimensions);

    let icon_data_url = extract_exe_icon_data_url(&canonical_exe);

    Ok(Game {
        id: format!("manual:{}", Uuid::new_v4()),
        title,
        executable_path: canonical_exe.clone(),
        executable_name: exe_name.clone(),
        match_executables: vec![exe_name],
        install_dir: install_dir.clone(),
        source: GameSource::Manual,
        source_id: None,
        category: input
            .category
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| "Ação".to_string()),
        playtime_seconds: 0,
        last_played: None,
        added_at: Utc::now().to_rfc3339(),
        size_bytes,
        drive_letter: extract_drive_letter(&canonical_exe),
        is_favorite: false,
        is_installed: true,
        cover_path,
        hero_path: None,
        header_path: None,
        cover_width: cover_dims.map(|(w, _)| w),
        cover_height: cover_dims.map(|(_, h)| h),
        cover_source: if manual_cover {
            Some("Manual".to_string())
        } else {
            None
        },
        manual_cover,
        icon_data_url,
        launch_args: input.launch_args.unwrap_or_default(),
        custom_title: true,
        is_running: false,
        current_session_seconds: 0,
    })
}

pub fn launch_game_process(game: &Game) -> Result<u32, String> {
    let exe_path = Path::new(&game.executable_path);
    if !exe_path.exists() {
        // Fallback to steam protocol if this is a Steam game whose exe moved
        if let (GameSource::Steam, Some(appid)) = (&game.source, &game.source_id) {
            let uri = format!("steam://rungameid/{}", appid);
            let child = Command::new("cmd")
                .args(["/C", "start", "", &uri])
                .spawn()
                .map_err(|e| format!("Falha ao abrir jogo via Steam: {}", e))?;
            return Ok(child.id());
        }
        return Err(format!(
            "Executável não encontrado no disco: {}",
            game.executable_path
        ));
    }

    let mut cmd = Command::new(exe_path);
    if let Some(parent) = exe_path.parent() {
        cmd.current_dir(parent);
    }

    let args_trimmed = game.launch_args.trim();
    if !args_trimmed.is_empty() {
        for part in split_launch_args(args_trimmed) {
            cmd.arg(part);
        }
    }

    let child = cmd
        .spawn()
        .map_err(|e| format!("Erro ao iniciar '{}': {}", game.title, e))?;

    Ok(child.id())
}

fn split_launch_args(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;

    for ch in raw.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ' ' | '\t' if !in_quotes => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

pub fn open_in_explorer(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    if !p.exists() {
        return Err(format!("Caminho não encontrado: {}", path));
    }
    if p.is_file() {
        Command::new("explorer.exe")
            .arg(format!("/select,{}", path))
            .spawn()
            .map_err(|e| format!("Erro ao abrir Explorer: {}", e))?;
    } else {
        Command::new("explorer.exe")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Erro ao abrir pasta: {}", e))?;
    }
    Ok(())
}

pub fn open_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return Err("URL inválida para abertura no navegador.".to_string());
    }
    Command::new("cmd")
        .args(["/C", "start", "", trimmed])
        .spawn()
        .map_err(|e| format!("Falha ao abrir navegador: {}", e))?;
    Ok(())
}

pub fn set_windows_autostart(enabled: bool) -> Result<(), String> {
    let run_key = to_wide_null(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let val_name = to_wide_null("NexusGameHub");

    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            run_key.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        );
        if status != 0 {
            return Err(format!(
                "Não foi possível abrir registro de inicialização (código {}).",
                status
            ));
        }

        let result = if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Erro ao obter executável atual: {}", e))?;
            let quoted = format!("\"{}\"", exe.to_string_lossy());
            let wide_val = to_wide_null(&quoted);
            let set_status = RegSetValueExW(
                hkey,
                val_name.as_ptr(),
                0,
                REG_SZ,
                wide_val.as_ptr() as *const u8,
                (wide_val.len() * 2) as u32,
            );
            if set_status == 0 {
                Ok(())
            } else {
                Err(format!(
                    "Falha ao registrar inicialização automática (código {}).",
                    set_status
                ))
            }
        } else {
            let del_status = RegDeleteValueW(hkey, val_name.as_ptr());
            // ERROR_FILE_NOT_FOUND (2) is fine when disabling
            if del_status == 0 || del_status == 2 {
                Ok(())
            } else {
                Err(format!(
                    "Falha ao remover inicialização automática (código {}).",
                    del_status
                ))
            }
        };

        RegCloseKey(hkey);
        result
    }
}
