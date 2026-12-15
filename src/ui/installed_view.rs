use crate::format::{
    contains_ignore_case, format_bytes, format_playtime, format_session_clock, source_label,
};
use crate::models::Game;
use crate::ui::game_artwork::{ArtworkVariant, GameArtwork};
use crate::ui::icons::Icon;
use dioxus::prelude::*;
use std::sync::Arc;
use std::time::Duration;

const INSTALLED_PAGE_SIZE: usize = 60;

#[component]
pub fn InstalledView(
    games: ReadSignal<Vec<Arc<Game>>>,
    global_search: ReadSignal<String>,
    on_play_game: EventHandler<Arc<Game>>,
    on_select_game: EventHandler<Arc<Game>>,
    on_toggle_favorite: EventHandler<Arc<Game>>,
    on_open_folder: EventHandler<Arc<Game>>,
    on_remove_game: EventHandler<Arc<Game>>,
) -> Element {
    let mut local_filter_input = use_signal(String::new);
    let mut debounced_local_filter = use_signal(String::new);
    let mut filter_seq = use_signal(|| 0u64);
    let mut open_menu_id = use_signal(|| Option::<String>::None);
    let mut visible_limit = use_signal(|| INSTALLED_PAGE_SIZE);

    use_effect(move || {
        let _ = global_search.read();
        let _ = debounced_local_filter.read();
        if *visible_limit.peek() != INSTALLED_PAGE_SIZE {
            visible_limit.set(INSTALLED_PAGE_SIZE);
        }
    });

    // Memoized filtering & sorting: opening the floating context menu never re-sorts the list!
    let installed_memo = use_memo(move || {
        let all = games.read();
        let local_q = debounced_local_filter.read();
        let q = if !local_q.trim().is_empty() {
            local_q.trim().to_lowercase()
        } else {
            global_search.read().trim().to_lowercase()
        };

        let mut installed: Vec<Arc<Game>> = all
            .iter()
            .filter(|g| g.is_installed)
            .filter(|g| {
                if q.is_empty() {
                    return true;
                }
                contains_ignore_case(&g.title, &q)
                    || contains_ignore_case(&g.executable_name, &q)
                    || contains_ignore_case(g.drive_letter.as_deref().unwrap_or(""), &q)
                    || contains_ignore_case(source_label(&g.source), &q)
            })
            .cloned()
            .collect();

        installed.sort_by(|a, b| {
            b.is_running
                .cmp(&a.is_running)
                .then_with(|| b.size_bytes.cmp(&a.size_bytes))
        });

        let total_bytes: u64 = installed.iter().map(|g| g.size_bytes).sum();
        (installed, total_bytes)
    });

    let filter_str = local_filter_input.read().clone();
    let active_menu_id = open_menu_id.read().clone();
    let limit = *visible_limit.read();
    let memo_guard = installed_memo.read();
    let (ref installed, total_bytes) = *memo_guard;
    let count = installed.len();
    let remaining_count = count.saturating_sub(limit);
    let visible_installed: Vec<Arc<Game>> = installed.iter().take(limit).cloned().collect();
    drop(memo_guard);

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
                        oninput: move |e| {
                            let val = e.value();
                            local_filter_input.set(val.clone());
                            let seq = *filter_seq.read() + 1;
                            filter_seq.set(seq);
                            if val.trim().is_empty() {
                                debounced_local_filter.set(String::new());
                            } else {
                                spawn(async move {
                                    tokio::time::sleep(Duration::from_millis(120)).await;
                                    if *filter_seq.read() == seq {
                                        debounced_local_filter.set(val);
                                    }
                                });
                            }
                        },
                    }
                }
            }

            if count == 0 {
                div { class: "empty-state",
                    h3 { "Nenhum jogo instalado encontrado" }
                    p {
                        "Nenhum executável local corresponde ao filtro atual. Use \"Escanear PC\" ou adicione um jogo manualmente."
                    }
                }
            } else {
                div { class: "installed-list",
                    for game in visible_installed {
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

            if remaining_count > 0 {
                div { style: "display: flex; justify-content: center; margin-top: 18px;",
                    button {
                        r#type: "button",
                        class: "glass-btn",
                        onclick: move |_| {
                            let next = *visible_limit.read() + INSTALLED_PAGE_SIZE;
                            visible_limit.set(next);
                        },
                        span { "Mostrar mais jogos ({remaining_count} restantes)" }
                    }
                }
            }
        }
    }
}
