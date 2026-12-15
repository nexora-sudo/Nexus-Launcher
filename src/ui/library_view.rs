use crate::format::{
    contains_ignore_case, format_bytes, format_playtime, format_session_clock, source_label,
};
use crate::models::Game;
use crate::ui::game_artwork::{ArtworkVariant, GameArtwork};
use crate::ui::icons::Icon;
use dioxus::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

const LIBRARY_PAGE_SIZE: usize = 60;

#[component]
pub fn LibraryView(
    games: ReadSignal<Vec<Arc<Game>>>,
    search_query: ReadSignal<String>,
    on_play_game: EventHandler<Arc<Game>>,
    on_select_game: EventHandler<Arc<Game>>,
    on_toggle_favorite: EventHandler<Arc<Game>>,
) -> Element {
    let mut selected_category = use_signal(|| "all".to_string());
    let mut sort_key = use_signal(|| "name".to_string());
    let mut view_mode = use_signal(|| "grid".to_string());
    let mut visible_limit = use_signal(|| LIBRARY_PAGE_SIZE);

    // Reset progressive pagination whenever the active search query changes
    use_effect(move || {
        let _ = search_query.read();
        if *visible_limit.peek() != LIBRARY_PAGE_SIZE {
            visible_limit.set(LIBRARY_PAGE_SIZE);
        }
    });

    let categories_memo = use_memo(move || {
        let all = games.read();
        let mut counts: HashMap<String, usize> = HashMap::new();
        for g in all.iter() {
            let cat = if g.category.is_empty() {
                "Outros".to_string()
            } else {
                g.category.clone()
            };
            *counts.entry(cat).or_insert(0) += 1;
        }
        let mut categories: Vec<(String, usize)> = counts.into_iter().collect();
        categories.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        (categories, all.len())
    });

    let filtered_memo = use_memo(move || {
        let all = games.read();
        let cur_cat = selected_category.read();
        let cur_sort = sort_key.read();
        let q = search_query.read().trim().to_lowercase();

        let mut filtered: Vec<Arc<Game>> = all
            .iter()
            .filter(|g| {
                if *cur_cat != "all" && g.category != *cur_cat {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                contains_ignore_case(&g.title, &q)
                    || contains_ignore_case(&g.category, &q)
                    || contains_ignore_case(source_label(&g.source), &q)
                    || contains_ignore_case(&g.executable_name, &q)
            })
            .cloned()
            .collect();

        match cur_sort.as_str() {
            "playtime" => filtered.sort_by(|a, b| b.playtime_seconds.cmp(&a.playtime_seconds)),
            "recent" => filtered.sort_by(|a, b| b.last_played.cmp(&a.last_played)),
            "size" => filtered.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes)),
            _ => filtered.sort_by(|a, b| {
                a.title
                    .as_bytes()
                    .iter()
                    .map(|c| c.to_ascii_lowercase())
                    .cmp(b.title.as_bytes().iter().map(|c| c.to_ascii_lowercase()))
            }),
        }
        filtered
    });

    let (categories, total_games) = categories_memo.read().clone();
    let cur_cat = selected_category.read().clone();
    let cur_sort = sort_key.read().clone();
    let cur_view = view_mode.read().clone();
    let limit = *visible_limit.read();
    let filtered = filtered_memo.read();
    let filtered_total = filtered.len();
    let remaining_count = filtered_total.saturating_sub(limit);
    let visible_games: Vec<Arc<Game>> = filtered.iter().take(limit).cloned().collect();
    drop(filtered);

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
                        onchange: move |e| {
                            sort_key.set(e.value());
                            visible_limit.set(LIBRARY_PAGE_SIZE);
                        },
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
                    onclick: move |_| {
                        selected_category.set("all".to_string());
                        visible_limit.set(LIBRARY_PAGE_SIZE);
                    },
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
                                onclick: move |_| {
                                    selected_category.set(cat_click.clone());
                                    visible_limit.set(LIBRARY_PAGE_SIZE);
                                },
                                "{cat} ({count})"
                            }
                        }
                    }
                }
            }

            if filtered_total == 0 {
                div { class: "empty-state",
                    h3 { "Nenhum jogo encontrado para este filtro" }
                    p {
                        "Ajuste o termo de busca, selecione outra categoria ou adicione um executável (.exe) manualmente à sua biblioteca."
                    }
                }
            } else if cur_view == "grid" {
                div { class: "library-grid",
                    for game in visible_games {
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
                    for game in visible_games {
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

            if remaining_count > 0 {
                div { style: "display: flex; justify-content: center; margin-top: 18px;",
                    button {
                        r#type: "button",
                        class: "glass-btn",
                        onclick: move |_| {
                            let next = *visible_limit.read() + LIBRARY_PAGE_SIZE;
                            visible_limit.set(next);
                        },
                        span { "Mostrar mais jogos ({remaining_count} restantes)" }
                    }
                }
            }
        }
    }
}
