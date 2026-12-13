use crate::format::{format_bytes, format_playtime, format_session_clock, source_label};
use crate::models::Game;
use crate::ui::game_artwork::{ArtworkVariant, GameArtwork};
use crate::ui::icons::Icon;
use dioxus::prelude::*;
use std::collections::HashMap;

#[component]
pub fn LibraryView(
    games: Vec<Game>,
    search_query: String,
    on_play_game: EventHandler<Game>,
    on_select_game: EventHandler<Game>,
    on_toggle_favorite: EventHandler<Game>,
) -> Element {
    let mut selected_category = use_signal(|| "all".to_string());
    let mut sort_key = use_signal(|| "name".to_string());
    let mut view_mode = use_signal(|| "grid".to_string());

    let mut counts: HashMap<String, usize> = HashMap::new();
    for g in &games {
        let cat = if g.category.is_empty() {
            "Outros".to_string()
        } else {
            g.category.clone()
        };
        *counts.entry(cat).or_insert(0) += 1;
    }
    let mut categories: Vec<(String, usize)> = counts.into_iter().collect();
    categories.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let cur_cat = selected_category.read().clone();
    let cur_sort = sort_key.read().clone();
    let cur_view = view_mode.read().clone();
    let q = search_query.trim().to_lowercase();

    let mut filtered: Vec<Game> = games
        .iter()
        .filter(|g| {
            if cur_cat != "all" && g.category != cur_cat {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            g.title.to_lowercase().contains(&q)
                || g.category.to_lowercase().contains(&q)
                || source_label(&g.source).to_lowercase().contains(&q)
                || g.executable_name.to_lowercase().contains(&q)
        })
        .cloned()
        .collect();

    match cur_sort.as_str() {
        "playtime" => filtered.sort_by(|a, b| b.playtime_seconds.cmp(&a.playtime_seconds)),
        "recent" => filtered.sort_by(|a, b| b.last_played.cmp(&a.last_played)),
        "size" => filtered.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes)),
        _ => filtered.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
    }

    let total_games = games.len();

    rsx! {
        div {
            div { class: "view-header",
                div { class: "view-title-group",
                    h1 { class: "view-title",
                        Icon { name: "gamepad", size: 24 }
                        span { "Biblioteca" }
                    }
                    p { class: "view-subtitle",
                        "Todos os jogos detectados no PC e adicionados manualmente ({total_games})"
                    }
                }

                div { class: "toolbar-controls",
                    select {
                        class: "glass-select",
                        value: "{cur_sort}",
                        "aria-label": "Ordenar biblioteca",
                        onchange: move |e| sort_key.set(e.value()),
                        option { value: "name", "Ordenar por: Nome" }
                        option { value: "playtime", "Ordenar por: Tempo de Jogo" }
                        option { value: "recent", "Ordenar por: Recentes" }
                        option { value: "size", "Ordenar por: Tamanho" }
                    }

                    div { class: "segmented-toggle", role: "group", "aria-label": "Modo de visualização",
                        button {
                            r#type: "button",
                            class: if cur_view == "grid" { "active" } else { "" },
                            title: "Visualização em grade",
                            "aria-label": "Grade",
                            onclick: move |_| view_mode.set("grid".to_string()),
                            Icon { name: "grid", size: 15 }
                        }
                        button {
                            r#type: "button",
                            class: if cur_view == "list" { "active" } else { "" },
                            title: "Visualização em lista",
                            "aria-label": "Lista",
                            onclick: move |_| view_mode.set("list".to_string()),
                            Icon { name: "list", size: 15 }
                        }
                    }
                }
            }

            div { class: "filter-pills", role: "tablist", "aria-label": "Filtrar por categoria",
                button {
                    r#type: "button",
                    class: if cur_cat == "all" { "filter-pill active" } else { "filter-pill" },
                    onclick: move |_| selected_category.set("all".to_string()),
                    "Todos ({total_games})"
                }
                for (cat, count) in categories {
                    {
                        let cat_click = cat.clone();
                        let active = cur_cat == cat;
                        rsx! {
                            button {
                                key: "{cat}",
                                r#type: "button",
                                class: if active { "filter-pill active" } else { "filter-pill" },
                                onclick: move |_| selected_category.set(cat_click.clone()),
                                "{cat} ({count})"
                            }
                        }
                    }
                }
            }

            if filtered.is_empty() {
                div { class: "empty-state",
                    h3 { "Nenhum jogo encontrado para este filtro" }
                    p {
                        "Ajuste o termo de busca, selecione outra categoria ou adicione um executável (.exe) manualmente à sua biblioteca."
                    }
                }
            } else if cur_view == "grid" {
                div { class: "library-grid",
                    for game in filtered {
                        {
                            let g_sel = game.clone();
                            let g_fav = game.clone();
                            let g_play = game.clone();
                            let fav_cls = if game.is_favorite { "card-fav-btn is-fav" } else { "card-fav-btn" };
                            let star_fill = if game.is_favorite { "currentColor" } else { "none" };
                            rsx! {
                                article {
                                    key: "{game.id}",
                                    class: "game-card",
                                    onclick: move |_| on_select_game.call(g_sel.clone()),
                                    div { class: "game-card-poster",
                                        GameArtwork {
                                            game: game.clone(),
                                            variant: ArtworkVariant::Cover,
                                        }
                                        if game.is_running {
                                            span { class: "card-running-pill",
                                                span { class: "pulse-dot", style: "background: #34d399;" }
                                                "{format_session_clock(game.current_session_seconds)}"
                                            }
                                        }
                                        button {
                                            r#type: "button",
                                            class: "{fav_cls}",
                                            onclick: move |e| {
                                                e.stop_propagation();
                                                on_toggle_favorite.call(g_fav.clone());
                                            },
                                            Icon { name: "star", size: 14, fill: star_fill.to_string() }
                                        }
                                        div { class: "game-card-overlay",
                                            button {
                                                r#type: "button",
                                                class: "primary-btn primary-btn-sm",
                                                style: "width: 100%;",
                                                onclick: move |e| {
                                                    e.stop_propagation();
                                                    on_play_game.call(g_play.clone());
                                                },
                                                Icon { name: "play", size: 14, fill: "currentColor".to_string() }
                                                span { "Jogar" }
                                            }
                                        }
                                    }
                                    div { class: "game-card-body",
                                        h3 { class: "game-card-title", title: "{game.title}", "{game.title}" }
                                        div { class: "game-card-sub",
                                            span { "{format_playtime(game.playtime_seconds)}" }
                                            span { "{source_label(&game.source)}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                div { class: "installed-list",
                    for game in filtered {
                        {
                            let g_sel1 = game.clone();
                            let g_sel2 = game.clone();
                            let g_fav = game.clone();
                            let g_play = game.clone();
                            let star_color = if game.is_favorite { "var(--star-color)" } else { "currentColor" };
                            let star_fill = if game.is_favorite { "var(--star-color)" } else { "none" };
                            rsx! {
                                div { key: "{game.id}", class: "installed-row",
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
                                            span { class: "source-chip", "{source_label(&game.source)}" }
                                            span { class: "source-chip", "{game.category}" }
                                        }
                                        div { class: "installed-details",
                                            span { "{format_playtime(game.playtime_seconds)}" }
                                            span { "•" }
                                            span { "{format_bytes(game.size_bytes)}" }
                                            if let Some(ref drv) = game.drive_letter {
                                                span { "•" }
                                                span { "Disco {drv}" }
                                            }
                                        }
                                    }
                                    div { class: "installed-actions",
                                        button {
                                            r#type: "button",
                                            class: "glass-btn glass-btn-icon",
                                            title: if game.is_favorite { "Remover favorito" } else { "Favoritar" },
                                            onclick: move |_| on_toggle_favorite.call(g_fav.clone()),
                                            Icon {
                                                name: "star",
                                                size: 15,
                                                color: star_color.to_string(),
                                                fill: star_fill.to_string(),
                                            }
                                        }
                                        button {
                                            r#type: "button",
                                            class: "primary-btn primary-btn-sm",
                                            onclick: move |_| on_play_game.call(g_play.clone()),
                                            Icon { name: "play", size: 14, fill: "currentColor".to_string() }
                                            span { "Jogar" }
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
