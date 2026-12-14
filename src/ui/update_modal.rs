use crate::format::{format_bytes, format_local_datetime};
use crate::ui::icons::Icon;
use crate::updater::{self, UpdateInfo};
use dioxus::prelude::*;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
enum ChangelogBlock {
    Heading(String),
    Bullet { lead: Option<String>, rest: String },
    Paragraph(String),
}

fn parse_changelog_blocks(md: &str) -> Vec<ChangelogBlock> {
    let mut blocks = Vec::new();
    for raw_line in md.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line == "---" || line == "***" {
            continue;
        }
        if let Some(h) = line
            .strip_prefix("### ")
            .or_else(|| line.strip_prefix("## "))
            .or_else(|| line.strip_prefix("# "))
        {
            let clean = h.trim().replace("**", "");
            if !clean.is_empty() {
                blocks.push(ChangelogBlock::Heading(clean));
            }
            continue;
        }
        if let Some(item) = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .or_else(|| line.strip_prefix("• "))
        {
            let item = item.trim();
            if let Some(after_open) = item.strip_prefix("**") {
                if let Some(close_idx) = after_open.find("**") {
                    let lead = after_open[..close_idx]
                        .trim()
                        .trim_end_matches(':')
                        .trim()
                        .to_string();
                    let rest = after_open[close_idx + 2..]
                        .trim()
                        .trim_start_matches(':')
                        .trim()
                        .replace('`', "")
                        .replace("**", "");
                    blocks.push(ChangelogBlock::Bullet {
                        lead: if lead.is_empty() { None } else { Some(lead) },
                        rest,
                    });
                    continue;
                }
            }
            blocks.push(ChangelogBlock::Bullet {
                lead: None,
                rest: item.replace('`', "").replace("**", ""),
            });
            continue;
        }

        let clean = line.replace('`', "").replace("**", "");
        if !clean.is_empty() {
            blocks.push(ChangelogBlock::Paragraph(clean));
        }
    }
    blocks
}

#[derive(Debug, Clone, PartialEq)]
enum InstallState {
    Idle,
    Working { percent: u8, stage: String },
    SimulatedComplete,
    Error(String),
}

#[component]
pub fn UpdateModal(
    info: UpdateInfo,
    on_close: EventHandler<()>,
    on_skip_version: EventHandler<String>,
    on_open_github: EventHandler<String>,
) -> Element {
    let mut install_state = use_signal(|| InstallState::Idle);
    let blocks = parse_changelog_blocks(&info.changelog);

    let is_working = matches!(*install_state.read(), InstallState::Working { .. });
    let is_sim_done = matches!(*install_state.read(), InstallState::SimulatedComplete);

    let github_url = info.html_url.clone();
    let skip_ver = info.latest_version.clone();
    let info_for_update = info.clone();
    let can_direct_download = info.is_simulated || info.download_url.is_some();

    let start_update = move |_| {
        if matches!(*install_state.read(), InstallState::Working { .. }) {
            return;
        }
        let target = info_for_update.clone();

        if target.is_simulated {
            // Safe simulated update flow exclusively for the Debug build
            install_state.set(InstallState::Working {
                percent: 12,
                stage: "Conectando ao GitHub Releases (simulação)...".to_string(),
            });
            spawn(async move {
                let steps = [
                    (36u8, "Baixando NexusGameHub.exe (simulação)..."),
                    (74u8, "Validando cabeçalho PE e integridade (simulação)..."),
                    (100u8, "Pronto para reiniciar (simulação concluída)."),
                ];
                for (pct, label) in steps {
                    tokio::time::sleep(Duration::from_millis(550)).await;
                    install_state.set(InstallState::Working {
                        percent: pct,
                        stage: label.to_string(),
                    });
                }
                tokio::time::sleep(Duration::from_millis(350)).await;
                install_state.set(InstallState::SimulatedComplete);
            });
            return;
        }

        // Real Windows download + atomic swap + relaunch
        let progress_shared = Arc::new(Mutex::new((5u8, "Iniciando download...".to_string())));
        let progress_worker = Arc::clone(&progress_shared);
        let progress_poll = Arc::clone(&progress_shared);

        install_state.set(InstallState::Working {
            percent: 5,
            stage: "Conectando ao GitHub Releases...".to_string(),
        });

        spawn(async move {
            let handle = tokio::task::spawn_blocking(move || {
                updater::download_and_schedule_windows_update(&target, |pct, msg| {
                    if let Ok(mut g) = progress_worker.lock() {
                        *g = (pct, msg.to_string());
                    }
                })
            });

            loop {
                if handle.is_finished() {
                    break;
                }
                if let Ok(g) = progress_poll.lock() {
                    install_state.set(InstallState::Working {
                        percent: g.0,
                        stage: g.1.clone(),
                    });
                }
                tokio::time::sleep(Duration::from_millis(120)).await;
            }

            match handle.await {
                Ok(Ok(())) => {
                    install_state.set(InstallState::Working {
                        percent: 100,
                        stage: "Aplicando atualização e reiniciando Nexus...".to_string(),
                    });
                    tokio::time::sleep(Duration::from_millis(400)).await;
                    std::process::exit(0);
                }
                Ok(Err(err)) => {
                    install_state.set(InstallState::Error(err));
                }
                Err(e) => {
                    install_state.set(InstallState::Error(format!("Erro interno no atualizador: {}", e)));
                }
            }
        });
    };

    let asset_size_str = info.asset_size_bytes.map(format_bytes);
    let pub_date_str = info.published_at.as_deref().map(format_local_datetime);
    let primary_btn_label = if is_working {
        "Atualizando..."
    } else if info.is_simulated {
        "Simular Download"
    } else {
        "Atualizar Agora"
    };
    let primary_icon_name = if is_working { "refresh" } else { "download" };
    let primary_icon_cls = if is_working {
        "spin".to_string()
    } else {
        String::new()
    };
    let current_state = install_state.read().clone();

    rsx! {
        div {
            class: "modal-backdrop",
            onclick: move |_| {
                if !is_working {
                    on_close.call(());
                }
            },
            div {
                class: "modal-card update-modal-card",
                role: "dialog",
                "aria-modal": "true",
                "aria-labelledby": "update-modal-title",
                onclick: move |e| e.stop_propagation(),

                div { class: "modal-header",
                    div { class: "update-title-row",
                        div { class: "update-icon-badge",
                            Icon { name: "download", size: 18 }
                        }
                        div {
                            h3 { id: "update-modal-title", "Atualização Disponível" }
                            p { class: "update-subtitle", "{info.release_name}" }
                        }
                    }
                    button {
                        r#type: "button",
                        class: "icon-btn-subtle",
                        disabled: is_working,
                        "aria-label": "Fechar janela de atualização",
                        onclick: move |_| on_close.call(()),
                        Icon { name: "x", size: 16 }
                    }
                }

                div { class: "update-version-strip",
                    div { class: "update-version-flow",
                        span { class: "version-chip current", "{info.current_version}" }
                        Icon { name: "arrow-right", size: 14, class: "version-arrow".to_string() }
                        span { class: "version-chip latest", "{info.latest_version}" }
                    }
                    div { class: "update-meta-chips",
                        if info.is_simulated {
                            span { class: "update-sim-badge",
                                Icon { name: "flask", size: 12 }
                                span { "Simulação Debug" }
                            }
                        }
                        if let Some(ref sz_str) = asset_size_str {
                            span { class: "source-chip", "{sz_str}" }
                        }
                        if let Some(ref dt_str) = pub_date_str {
                            span { class: "source-chip", "{dt_str}" }
                        }
                    }
                }

                div { class: "update-changelog-panel",
                    div { class: "update-changelog-header", "O que mudou nesta versão" }
                    div { class: "update-changelog-scroll",
                        for (idx, block) in blocks.iter().enumerate() {
                            div { key: "{idx}",
                                match block {
                                    ChangelogBlock::Heading(text) => rsx! {
                                        h4 { class: "changelog-heading", "{text}" }
                                    },
                                    ChangelogBlock::Bullet { lead, rest } => rsx! {
                                        div { class: "changelog-bullet",
                                            span { class: "changelog-dot" }
                                            span {
                                                if let Some(ref l) = lead {
                                                    strong { "{l}: " }
                                                }
                                                "{rest}"
                                            }
                                        }
                                    },
                                    ChangelogBlock::Paragraph(text) => rsx! {
                                        p { class: "changelog-para", "{text}" }
                                    },
                                }
                            }
                        }
                    }
                }

                match current_state {
                    InstallState::Working { percent, stage } => {
                        let scale = (percent as f64 / 100.0).clamp(0.04, 1.0);
                        let bar_style = format!("transform: scaleX({:.4});", scale);
                        rsx! {
                            div { class: "update-progress-box",
                                div { class: "update-progress-row",
                                    span { "{stage}" }
                                    strong { "{percent}%" }
                                }
                                div { class: "disk-bar-track",
                                    div {
                                        class: "disk-bar-fill",
                                        style: "{bar_style}",
                                    }
                                }
                            }
                        }
                    }
                    InstallState::SimulatedComplete => rsx! {
                        div { class: "update-success-banner",
                            Icon { name: "check", size: 16 }
                            span {
                                "Simulação concluída com sucesso! Na build de produção, o novo NexusGameHub.exe seria baixado, validado e reiniciado automaticamente."
                            }
                        }
                    },
                    InstallState::Error(err) => rsx! {
                        div { class: "form-error", "{err}" }
                    },
                    InstallState::Idle => rsx! {},
                }

                div { class: "update-modal-footer",
                    if !info.is_simulated && !is_working {
                        button {
                            r#type: "button",
                            class: "update-skip-btn",
                            onclick: move |_| on_skip_version.call(skip_ver.clone()),
                            "Ignorar {info.latest_version}"
                        }
                    } else {
                        span {}
                    }

                    div { class: "update-footer-actions",
                        button {
                            r#type: "button",
                            class: "glass-btn",
                            disabled: is_working,
                            onclick: move |_| on_open_github.call(github_url.clone()),
                            Icon { name: "external-link", size: 14 }
                            span { "Abrir no GitHub" }
                        }

                        if is_sim_done {
                            button {
                                r#type: "button",
                                class: "primary-btn primary-btn-sm",
                                onclick: move |_| on_close.call(()),
                                Icon { name: "check", size: 14 }
                                span { "Concluir Simulação" }
                            }
                        } else {
                            button {
                                r#type: "button",
                                class: "glass-btn",
                                disabled: is_working,
                                onclick: move |_| on_close.call(()),
                                "Mais tarde"
                            }
                            if can_direct_download {
                                button {
                                    r#type: "button",
                                    class: "primary-btn primary-btn-sm",
                                    disabled: is_working,
                                    onclick: start_update,
                                    Icon {
                                        name: primary_icon_name,
                                        size: 14,
                                        class: primary_icon_cls,
                                    }
                                    span { "{primary_btn_label}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
