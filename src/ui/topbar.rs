use crate::format::format_local_datetime;
use crate::models::{CoverSyncProgressPayload, Game};
use crate::ui::icons::Icon;
use dioxus::prelude::*;
use std::sync::Arc;

#[component]
pub fn TopBar(
    search_query: String,
    on_search_change: EventHandler<String>,
    theme_mode: String,
    effective_theme: String,
    on_cycle_theme_mode: EventHandler<()>,
    on_open_add_modal: EventHandler<()>,
    on_scan_now: EventHandler<()>,
    scanning: bool,
    cover_sync: Option<CoverSyncProgressPayload>,
    is_maximized: bool,
    on_toggle_maximize: EventHandler<()>,
    on_close_window: EventHandler<()>,
    running_games: Vec<Arc<Game>>,
    last_scan_at: Option<String>,
    on_simulate_update: Option<EventHandler<()>>,
) -> Element {
    let mut activity_open = use_signal(|| false);

    let theme_title = match theme_mode.as_str() {
        "auto" => format!(
            "Tema: Automático (Sistema atual: {}) — clique para alternar",
            if effective_theme == "dark" { "Escuro" } else { "Claro" }
        ),
        "dark" => "Tema: Escuro — clique para mudar para Claro".to_string(),
        _ => "Tema: Claro — clique para mudar para Automático".to_string(),
    };

    let theme_icon = match theme_mode.as_str() {
        "auto" => "monitor",
        "dark" => "sun",
        _ => "moon",
    };

    let has_running = !running_games.is_empty();
    let act_style = if has_running {
        "border-color: var(--live-border); color: var(--live-text);"
    } else {
        ""
    };

    rsx! {
        header {
            class: "nexus-topbar",
            onmousedown: move |_| {
                dioxus_desktop::window().drag();
            },
            ondoubleclick: move |_| {
                on_toggle_maximize.call(());
            },

            div {
                class: "search-box",
                onmousedown: move |e| e.stop_propagation(),
                Icon { name: "search", size: 16, class: "search-icon".to_string() }
                input {
                    r#type: "text",
                    class: "search-input",
                    placeholder: "Buscar jogos instalados ou adicionados...",
                    value: "{search_query}",
                    "aria-label": "Buscar jogos",
                    oninput: move |e| on_search_change.call(e.value()),
                }
                if !search_query.is_empty() {
                    button {
                        r#type: "button",
                        class: "search-clear",
                        "aria-label": "Limpar busca",
                        onclick: move |_| on_search_change.call(String::new()),
                        Icon { name: "x", size: 12 }
                    }
                }
            }

            div {
                class: "topbar-right",
                onmousedown: move |e| e.stop_propagation(),

                if let Some(ref prog) = cover_sync {
                    if prog.in_progress {
                        span {
                            class: "cover-sync-badge",
                            title: "Baixando capas de alta resolução em segundo plano",
                            Icon { name: "refresh", size: 12, class: "spin".to_string() }
                            span { "Capas {prog.completed}/{prog.total}" }
                        }
                    }
                }

                if cfg!(feature = "debug-updater") {
                    button {
                        r#type: "button",
                        class: "glass-btn debug-sim-btn",
                        title: "Simular uma nova atualização do GitHub (build Debug)",
                        onclick: move |_| {
                            if let Some(ref handler) = on_simulate_update {
                                handler.call(());
                            }
                        },
                        Icon { name: "flask", size: 14 }
                        span { "Simular Update" }
                    }
                }

                button {
                    r#type: "button",
                    class: "glass-btn",
                    title: "Adicionar jogo manualmente via arquivo .exe",
                    onclick: move |_| on_open_add_modal.call(()),
                    Icon { name: "plus", size: 15 }
                    span { "Adicionar .exe" }
                }

                button {
                    r#type: "button",
                    class: "glass-btn",
                    disabled: scanning,
                    title: "Escanear Steam, Xbox, Epic, GOG, Ubisoft e pastas locais",
                    onclick: move |_| on_scan_now.call(()),
                    Icon { name: "refresh", size: 14, class: if scanning { "spin".to_string() } else { String::new() } }
                    span { if scanning { "Escaneando..." } else { "Escanear PC" } }
                }

                button {
                    r#type: "button",
                    class: "glass-btn glass-btn-icon",
                    title: "{theme_title}",
                    "aria-label": "Alternar modo de tema (Escuro, Claro, Automático)",
                    onclick: move |_| on_cycle_theme_mode.call(()),
                    Icon { name: theme_icon, size: 16 }
                }

                div { style: "position: relative;",
                    button {
                        r#type: "button",
                        class: "glass-btn glass-btn-icon",
                        title: "Status do monitor de horas e scanner",
                        "aria-label": "Atividade do monitor",
                        style: "{act_style}",
                        onclick: move |_| {
                            let cur = *activity_open.read();
                            activity_open.set(!cur);
                        },
                        Icon { name: "activity", size: 16 }
                    }

                    if *activity_open.read() {
                        div {
                            class: "floating-menu",
                            style: "top: 56px; right: 118px; width: 290px; padding: 12px;",
                            div {
                                style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 8px;",
                                strong { style: "font-size: 0.85rem;", "Monitor em Segundo Plano" }
                                button {
                                    r#type: "button",
                                    class: "icon-btn-subtle",
                                    "aria-label": "Fechar painel",
                                    onclick: move |_| activity_open.set(false),
                                    Icon { name: "x", size: 13 }
                                }
                            }
                            div {
                                style: "font-size: 0.78rem; color: var(--text-secondary); line-height: 1.45;",
                                if has_running {
                                    div {
                                        div {
                                            style: "color: var(--live-text); font-weight: 600; margin-bottom: 4px;",
                                            "Contando tempo em tempo real:"
                                        }
                                        for g in &running_games {
                                            div { key: "{g.id}", style: "padding: 3px 0;", "• {g.title}" }
                                        }
                                    }
                                } else {
                                    div {
                                        "Nenhum jogo aberto no momento. Quando qualquer jogo da biblioteca iniciar (mesmo fora do Nexus), o tempo será contado automaticamente."
                                    }
                                }
                                if let Some(ref ts) = last_scan_at {
                                    div {
                                        style: "margin-top: 8px; color: var(--text-muted); font-size: 0.73rem;",
                                        "Último scan: {format_local_datetime(ts)}"
                                    }
                                }
                            }
                        }
                    }
                }

                div { class: "window-controls",
                    button {
                        r#type: "button",
                        class: "win-btn",
                        "aria-label": "Minimizar janela",
                        title: "Minimizar",
                        onclick: move |_| {
                            dioxus_desktop::window().set_minimized(true);
                        },
                        Icon { name: "minus", size: 14 }
                    }
                    button {
                        r#type: "button",
                        class: "win-btn",
                        "aria-label": if is_maximized { "Restaurar janela" } else { "Maximizar janela" },
                        title: if is_maximized { "Restaurar" } else { "Maximizar" },
                        onclick: move |_| on_toggle_maximize.call(()),
                        if is_maximized {
                            Icon { name: "copy", size: 12 }
                        } else {
                            Icon { name: "square", size: 12 }
                        }
                    }
                    button {
                        r#type: "button",
                        class: "win-btn close",
                        "aria-label": "Fechar janela",
                        title: "Fechar",
                        onclick: move |_| on_close_window.call(()),
                        Icon { name: "x", size: 15 }
                    }
                }
            }
        }
    }
}
