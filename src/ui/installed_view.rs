use crate::format::{format_bytes, format_playtime, format_session_clock, source_label};
use crate::models::Game;
use crate::ui::game_artwork::{ArtworkVariant, GameArtwork};
use crate::ui::icons::Icon;
use dioxus::prelude::*;

#[component]
pub fn InstalledView(
    games: Vec<Game>,
    global_search: String,
    on_play_game: EventHandler<Game>,
    on_select_game: EventHandler<Game>,
    on_toggle_favorite: EventHandler<Game>,
    on_open_folder: EventHandler<Game>,
    on_remove_game: EventHandler<Game>,
) -> Element {
    let mut local_filter = use_signal(String::new);
    let mut open_menu_id = use_signal(|| Option::<String>::None);

    let filter_str = local_filter.read().clone();
    let q = if !filter_str.trim().is_empty() {
        filter_str.trim().to_lowercase()
    } else {
        global_search.trim().to_lowercase()
    };

    let mut installed: Vec<Game> = games
        .iter()
        .filter(|g| g.is_installed)
        .filter(|g| {
            if q.is_empty() {
                return true;
            }
            g.title.to_lowercase().contains(&q)
                || g.executable_name.to_lowercase().contains(&q)
                || g.drive_letter
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&q)
                || source_label(&g.source).to_lowercase().contains(&q)
        })
        .cloned()
        .collect();

    installed.sort_by(|a, b| {
        b.is_running
            .cmp(&a.is_running)
            .then_with(|| b.size_bytes.cmp(&a.size_bytes))
    });

    let total_bytes: u64 = installed.iter().map(|g| g.size_bytes).sum();
    let count = installed.len();
    let active_menu_id = open_menu_id.read().clone();

    rsx! {
        div { onclick: move |_| open_menu_id.set(None),
            div { class: "view-header",
                div { class: "view-title-group",
                    h1 { class: "view-title",
                        Icon { name: "download", size: 23 }
                        span { "Instalados" }
                    }
                    p { class: "view-subtitle",
                        "Jogos instalados no seu PC ({count}) • {format_bytes(total_bytes)} ocupados"
                    }
                }

                div { class: "search-box", style: "width: 260px;",
                    Icon { name: "search", size: 15, class: "search-icon".to_string() }
                    input {
                        r#type: "text",
                        class: "search-input",
                        style: "height: 34px;",
                        placeholder: "Filtrar instalados...",
                        value: "{filter_str}",
                        "aria-label": "Filtrar jogos instalados",
                        oninput: move |e| local_filter.set(e.value()),
                    }
                }
            }

            if installed.is_empty() {
                div { class: "empty-state",
                    h3 { "Nenhum jogo instalado encontrado" }
                    p {
                        "Nenhum executável local corresponde ao filtro atual. Use \"Escanear PC\" ou adicione um jogo manualmente."
                    }
                }
            } else {
                div { class: "installed-list",
                    for game in installed {
                        {
                            let gid = game.id.clone();
                            let is_menu_open = active_menu_id.as_deref() == Some(gid.as_str());
                            let g_sel1 = game.clone();
                            let g_sel2 = game.clone();
                            let g_play = game.clone();
                            let g_fav = game.clone();
                            let g_det = game.clone();
                            let g_dir = game.clone();
                            let g_rem = game.clone();
                            let gid_toggle = gid.clone();
                            let star_color = if game.is_favorite { "var(--star-color)" } else { "currentColor" };
                            let star_fill = if game.is_favorite { "var(--star-color)" } else { "none" };
                            rsx! {
                                div {
                                    key: "{game.id}",
                                    class: "installed-row",
                                    style: "position: relative;",
                                    div {
                                        class: "installed-thumb",
                                        style: "cursor: pointer;",
                                        onclick: move |_| on_select_game.call(g_sel1.clone()),
                                        GameArtwork { game: game.clone(), variant: ArtworkVariant::Thumb }
                                    }
                                    div { class: "installed-meta",
                                        div { class: "installed-title-line",
                                            span {
                                                class: "installed-title",
                                                onclick: move |_| on_select_game.call(g_sel2.clone()),
                                                "{game.title}"
                                            }
                                            if game.is_running {
                                                span {
                                                    class: "source-chip",
                                                    style: "background: var(--live-bg); color: var(--live-text); border: 1px solid var(--live-border);",
                                                    "Jogando • {format_session_clock(game.current_session_seconds)}"
                                                }
                                            }
                                            span { class: "source-chip", "{source_label(&game.source)}" }
                                            if let Some(ref drv) = game.drive_letter {
                                                span { class: "source-chip", "{drv}" }
                                            }
                                        }
                                        div { class: "installed-details",
                                            span { "{format_playtime(game.playtime_seconds)}" }
                                            span { "•" }
                                            span { "{format_bytes(game.size_bytes)}" }
                                            span { "•" }
                                            span { title: "{game.executable_path}", "{game.executable_name}" }
                                        }
                                    }
                                    div { class: "installed-actions", style: "position: relative;",
                                        button {
                                            r#type: "button",
                                            class: "primary-btn primary-btn-sm",
                                            onclick: move |_| on_play_game.call(g_play.clone()),
                                            Icon { name: "play", size: 14, fill: "currentColor".to_string() }
                                            span { "Jogar" }
                                        }
                                        button {
                                            r#type: "button",
                                            class: "glass-btn glass-btn-icon",
                                            "aria-label": "Mais ações para {game.title}",
                                            onclick: move |e| {
                                                e.stop_propagation();
                                                if open_menu_id.read().as_deref() == Some(gid_toggle.as_str()) {
                                                    open_menu_id.set(None);
                                                } else {
                                                    open_menu_id.set(Some(gid_toggle.clone()));
                                                }
                                            },
                                            Icon { name: "more", size: 16 }
                                        }

                                        if is_menu_open {
                                            div {
                                                class: "floating-menu",
                                                style: "position: absolute; top: 42px; right: 0; z-index: 40;",
                                                onclick: move |e| e.stop_propagation(),
                                                button {
                                                    r#type: "button",
                                                    onclick: move |_| {
                                                        on_toggle_favorite.call(g_fav.clone());
                                                        open_menu_id.set(None);
                                                    },
                                                    Icon {
                                                        name: "star",
                                                        size: 14,
                                                        color: star_color.to_string(),
                                                        fill: star_fill.to_string(),
                                                    }
                                                    span {
                                                        if game.is_favorite { "Remover dos favoritos" } else { "Adicionar aos favoritos" }
                                                    }
                                                }
                                                button {
                                                    r#type: "button",
                                                    onclick: move |_| {
                                                        on_select_game.call(g_det.clone());
                                                        open_menu_id.set(None);
                                                    },
                                                    Icon { name: "pencil", size: 14 }
                                                    span { "Detalhes e editar" }
                                                }
                                                button {
                                                    r#type: "button",
                                                    onclick: move |_| {
                                                        on_open_folder.call(g_dir.clone());
                                                        open_menu_id.set(None);
                                                    },
                                                    Icon { name: "folder-open", size: 14 }
                                                    span { "Abrir pasta do jogo" }
                                                }
                                                button {
                                                    r#type: "button",
                                                    class: "danger",
                                                    onclick: move |_| {
                                                        on_remove_game.call(g_rem.clone());
                                                        open_menu_id.set(None);
                                                    },
                                                    Icon { name: "trash", size: 14 }
                                                    span { "Remover da biblioteca" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
