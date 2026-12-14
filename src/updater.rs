use crate::events::{AppEvent, EventBus};
use crate::models::AppData;
use crate::storage::save_data;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "nexora-sudo/Nexus-Launcher";
pub const CHECK_INTERVAL_HOURS: i64 = 24;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub release_name: String,
    pub changelog: String,
    pub published_at: Option<String>,
    pub html_url: String,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size_bytes: Option<u64>,
    pub is_simulated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UpdateCheckOutcome {
    UpdateAvailable(UpdateInfo),
    UpToDate {
        current_version: String,
        latest_version: String,
    },
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    published_at: Option<String>,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

/// Parse a semantic version string such as "v1.3.0", "1.3", or "v1.4.2-beta.1" into (major, minor, patch).
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    let core = cleaned.split(['-', '+']).next()?.trim();
    if core.is_empty() {
        return None;
    }
    let parts: Vec<&str> = core.split('.').collect();
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    let major = parts.first()?.parse::<u64>().ok()?;
    let minor = parts
        .get(1)
        .map(|p| p.parse::<u64>())
        .transpose()
        .ok()?
        .unwrap_or(0);
    let patch = parts
        .get(2)
        .map(|p| p.parse::<u64>())
        .transpose()
        .ok()?
        .unwrap_or(0);
    Some((major, minor, patch))
}

pub fn normalize_version_tag(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    format!("v{}", trimmed)
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Returns true if no check has been recorded or at least 24 hours have passed since the last check.
pub fn should_check_now(last_check_iso: Option<&str>, now: DateTime<Utc>) -> bool {
    let Some(raw) = last_check_iso else {
        return true;
    };
    let Ok(parsed) = DateTime::parse_from_rfc3339(raw) else {
        return true;
    };
    let elapsed = now.signed_duration_since(parsed.with_timezone(&Utc));
    elapsed >= ChronoDuration::hours(CHECK_INTERVAL_HOURS)
}

fn build_http_client(timeout_secs: u64) -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(format!("NexusGameHub/{}", CURRENT_VERSION))
        .build()
        .map_err(|e| format!("Falha ao inicializar cliente HTTP: {}", e))
}

/// Query GitHub Releases `/releases/latest` for `nexora-sudo/Nexus-Launcher`.
pub fn check_github_latest_release() -> Result<UpdateCheckOutcome, String> {
    let client = build_http_client(15)?;
    let url = format!("https://api.github.com/repos/{}/releases/latest", GITHUB_REPO);
    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("Não foi possível conectar ao GitHub: {}", e))?;

    let status = resp.status();
    if status.as_u16() == 404 {
        return Ok(UpdateCheckOutcome::UpToDate {
            current_version: normalize_version_tag(CURRENT_VERSION),
            latest_version: normalize_version_tag(CURRENT_VERSION),
        });
    }
    if status.as_u16() == 403 || status.as_u16() == 429 {
        return Err("Limite temporário da API do GitHub atingido. Tente novamente mais tarde.".to_string());
    }
    if !status.is_success() {
        return Err(format!("GitHub retornou erro HTTP {}.", status.as_u16()));
    }

    let release: GithubRelease = resp
        .json()
        .map_err(|e| format!("Resposta inválida da API de releases do GitHub: {}", e))?;

    if release.draft || release.prerelease {
        return Ok(UpdateCheckOutcome::UpToDate {
            current_version: normalize_version_tag(CURRENT_VERSION),
            latest_version: normalize_version_tag(CURRENT_VERSION),
        });
    }

    let latest_tag = normalize_version_tag(&release.tag_name);
    let current_tag = normalize_version_tag(CURRENT_VERSION);

    if !is_newer_version(CURRENT_VERSION, &release.tag_name) {
        return Ok(UpdateCheckOutcome::UpToDate {
            current_version: current_tag,
            latest_version: latest_tag,
        });
    }

    let chosen_asset = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("NexusGameHub.exe"))
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        });

    let changelog = release
        .body
        .unwrap_or_default()
        .trim()
        .to_string();

    let info = UpdateInfo {
        current_version: current_tag,
        latest_version: latest_tag.clone(),
        release_name: release
            .name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| format!("Nexus Launcher {}", latest_tag)),
        changelog: if changelog.is_empty() {
            "Nova versão disponível no GitHub com melhorias gerais e correções.".to_string()
        } else {
            changelog
        },
        published_at: release.published_at,
        html_url: release.html_url,
        download_url: chosen_asset.map(|a| a.browser_download_url.clone()),
        asset_name: chosen_asset.map(|a| a.name.clone()),
        asset_size_bytes: chosen_asset.map(|a| a.size),
        is_simulated: false,
    };

    Ok(UpdateCheckOutcome::UpdateAvailable(info))
}

/// Build a realistic simulated update payload (compiled ONLY when `--features debug-updater` is enabled).
#[cfg(feature = "debug-updater")]
pub fn build_simulated_update() -> UpdateInfo {
    let cur = normalize_version_tag(CURRENT_VERSION);
    let next = match parse_semver(CURRENT_VERSION) {
        Some((maj, min, _)) => format!("v{}.{}.0", maj, min + 1),
        None => "v1.4.0".to_string(),
    };
    UpdateInfo {
        current_version: cur,
        latest_version: next.clone(),
        release_name: format!("Nexus Launcher {} (Simulação Debug)", next),
        changelog: format!(
            "### Novidades da versão {next}\n\
             - **Verificador automático a cada 24 horas:** consulta o GitHub Releases em segundo plano sem travar a interface.\n\
             - **Janela de atualização Liquid Glass:** exibe número da versão, changelog formatado e progresso de download.\n\
             - **Atualização em 1 clique no Windows:** baixa o novo `NexusGameHub.exe`, valida o cabeçalho PE e substitui automaticamente ao reiniciar.\n\n\
             ### Correções e Melhorias\n\
             - Melhoria de contraste nos botões primários e abas com cores de destaque ciano.\n\
             - Remoção de cantos residuais na janela sem bordas do Windows 11.\n\
             - Modo de simulação seguro exclusivo da build Debug (nenhum arquivo real é alterado)."
        ),
        published_at: Some(Utc::now().to_rfc3339()),
        html_url: format!("https://github.com/{}/releases", GITHUB_REPO),
        download_url: Some(format!(
            "https://github.com/{}/releases/download/{}/NexusGameHub.exe",
            GITHUB_REPO, next
        )),
        asset_name: Some("NexusGameHub.exe".to_string()),
        asset_size_bytes: Some(6_840_320),
        is_simulated: true,
    }
}

/// Download the release `.exe` asset, verify PE header (`MZ`), write a self-replacing Windows batch script,
/// and launch it detached so the app can exit cleanly and restart on the new version.
pub fn download_and_schedule_windows_update<F>(
    info: &UpdateInfo,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(u8, &str),
{
    let download_url = info
        .download_url
        .as_deref()
        .ok_or_else(|| "Esta release não possui um arquivo .exe anexado para download automático.".to_string())?;

    on_progress(5, "Conectando ao GitHub Releases...");
    let client = build_http_client(180)?;
    let mut resp = client
        .get(download_url)
        .send()
        .map_err(|e| format!("Falha ao baixar atualização: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Erro ao baixar executável (HTTP {}).",
            resp.status().as_u16()
        ));
    }

    let total_expected = resp
        .content_length()
        .or(info.asset_size_bytes)
        .unwrap_or(0);

    let mut buffer: Vec<u8> = Vec::with_capacity(total_expected.min(64 * 1024 * 1024) as usize);
    let mut chunk = [0u8; 32 * 1024];
    let mut last_pct: u8 = 5;

    loop {
        let n = resp
            .read(&mut chunk)
            .map_err(|e| format!("Download interrompido: {}", e))?;
        if n == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..n]);
        if buffer.len() > 150 * 1024 * 1024 {
            return Err("Arquivo de atualização excedeu o limite de segurança (150 MB).".to_string());
        }
        if total_expected > 0 {
            let pct = (5 + ((buffer.len() as u64 * 85) / total_expected)).min(90) as u8;
            if pct >= last_pct + 2 {
                last_pct = pct;
                on_progress(pct, "Baixando nova versão do NexusGameHub.exe...");
            }
        }
    }

    on_progress(92, "Verificando integridade do executável...");
    if buffer.len() < 100_000 || &buffer[0..2] != b"MZ" {
        return Err("O arquivo baixado não é um executável Windows (.exe) válido.".to_string());
    }

    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Não foi possível localizar o executável atual: {}", e))?;
    let exe_dir = current_exe
        .parent()
        .ok_or_else(|| "Diretório do executável atual inválido.".to_string())?;

    let staged_exe: PathBuf = exe_dir.join("NexusGameHub.exe.new");
    std::fs::write(&staged_exe, &buffer).map_err(|e| {
        format!(
            "Sem permissão para gravar em {} ({}). Baixe manualmente pelo botão 'Abrir no GitHub'.",
            exe_dir.display(),
            e
        )
    })?;

    on_progress(97, "Preparando substituição e reinicialização...");

    let pid = std::process::id();
    let script_path = std::env::temp_dir().join(format!("nexus_updater_{}.cmd", pid));
    let cur_str = current_exe.to_string_lossy().replace('"', "");
    let new_str = staged_exe.to_string_lossy().replace('"', "");
    let bak_str = format!("{}.bak", cur_str);

    let batch = format!(
        "@echo off\r\n\
         setlocal\r\n\
         set \"CUR={cur}\"\r\n\
         set \"NEW={new}\"\r\n\
         set \"BAK={bak}\"\r\n\
         for /L %%i in (1,1,30) do (\r\n\
           tasklist /FI \"PID eq {pid}\" 2>NUL | find /I \"{pid}\" >NUL\r\n\
           if errorlevel 1 goto apply\r\n\
           ping 127.0.0.1 -n 2 >NUL\r\n\
         )\r\n\
         :apply\r\n\
         if exist \"%BAK%\" del /F /Q \"%BAK%\" >NUL 2>&1\r\n\
         move /Y \"%CUR%\" \"%BAK%\" >NUL 2>&1\r\n\
         move /Y \"%NEW%\" \"%CUR%\" >NUL 2>&1\r\n\
         if errorlevel 1 (\r\n\
           move /Y \"%BAK%\" \"%CUR%\" >NUL 2>&1\r\n\
           goto done\r\n\
         )\r\n\
         del /F /Q \"%BAK%\" >NUL 2>&1\r\n\
         start \"\" \"%CUR%\"\r\n\
         :done\r\n\
         del /F /Q \"%~f0\" >NUL 2>&1\r\n",
        cur = cur_str,
        new = new_str,
        bak = bak_str,
        pid = pid,
    );

    std::fs::write(&script_path, batch)
        .map_err(|e| format!("Falha ao preparar script de atualização: {}", e))?;

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        std::process::Command::new("cmd.exe")
            .args(["/C", &script_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Falha ao iniciar processo de atualização: {}", e))?;
    }

    on_progress(100, "Reiniciando Nexus Game Hub atualizado...");
    Ok(())
}

/// Spawn the background thread that checks GitHub Releases automatically every 24 hours.
pub fn spawn_background_update_checker(bus: EventBus, state: Arc<Mutex<AppData>>) {
    std::thread::spawn(move || {
        // Short initial delay so UI renders immediately on startup
        std::thread::sleep(Duration::from_secs(3));

        // Optional env trigger in debug-updater builds for live visual E2E testing
        #[cfg(feature = "debug-updater")]
        {
            if std::env::var("NEXUS_SIMULATE_UPDATE")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false)
            {
                bus.emit(AppEvent::UpdateAvailable(build_simulated_update()));
            }
        }

        loop {
            let (auto_enabled, last_check, skipped_ver) = {
                match state.lock() {
                    Ok(guard) => (
                        guard.settings.auto_check_updates,
                        guard.settings.last_update_check_at.clone(),
                        guard.settings.skipped_update_version.clone(),
                    ),
                    Err(_) => (false, None, None),
                }
            };

            if auto_enabled && should_check_now(last_check.as_deref(), Utc::now()) {
                if let Ok(outcome) = check_github_latest_release() {
                    let now_iso = Utc::now().to_rfc3339();
                    if let Ok(mut guard) = state.lock() {
                        guard.settings.last_update_check_at = Some(now_iso);
                        let _ = save_data(&guard);
                    }

                    if let UpdateCheckOutcome::UpdateAvailable(info) = outcome {
                        let is_skipped = skipped_ver
                            .as_deref()
                            .map(|s| s.eq_ignore_ascii_case(&info.latest_version))
                            .unwrap_or(false);
                        if !is_skipped {
                            bus.emit(AppEvent::UpdateAvailable(info));
                        }
                    }
                }
            }

            // Re-evaluate every 5 minutes so apps left open in System Tray still hit the 24h mark reliably
            std::thread::sleep(Duration::from_secs(300));
        }
    });
}
