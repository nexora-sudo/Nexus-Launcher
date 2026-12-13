use crate::format::{format_playtime, format_session_clock, source_label};
use crate::models::Game;
use crate::ui::game_artwork::{ArtworkVariant, GameArtwork};
use crate::ui::icons::Icon;
use dioxus::prelude::*;

#[component]
pub fn FavoritesView(
    games: Vec<Game>,
    search_query: String,
    on_play_game: EventHandler<Game>,
    on_select_game: EventHandler<Game>,
    on_toggle_favorite: EventHandler<Game>,
    on_go_to_library: EventHandler<()>,
) -> Element {
    let q = search_query.trim().to_lowercase();
    let mut favorites: Vec<Game> = games
        .iter()
        .filter(|g| g.is_favorite)
        .filter(|g| {
            if q.is_empty() {
                return true;
            }
            g.title.to_lowercase().contains(&q)
                || g.category.to_lowercase().contains(&q)
                || source_label(&g.source).to_lowercase().contains(&q)
        })
        .cloned()
        .collect();
    favorites.sort_by(|a, b| b.playtime_seconds.cmp(&a.playtime_seconds));
    let count = favorites.len();

    rsx! {
        div {
            div { class: "view-header",
                div { class: "view-title-group",
                    h1 { class: "view-title",
                        Icon { name: "star", size: 23 }
                        span { "Favoritos" }
                    }
                    p { class: "view-subtitle", "Seus jogos favoritos ({count})" }
                }
            }

            if favorites.is_empty() {
                div { class: "empty-state",
                    div { class: "empty-icon-wrap",
                        Icon { name: "star", size: 24 }
                    }
                    h3 { "Nenhum jogo marcado como favorito" }
                    p {
                        "Clique na estrela de qualquer jogo em Início, Biblioteca ou Instalados para fixá-lo aqui com acesso rápido."
                    }
                    button {
                        r#type: "button",
                        class: "primary-btn",
                        onclick: move |_| on_go_to_library.call(()),
                        Icon { name: "grid", size: 15 }
                        span { "Explorar Biblioteca" }
                    }
                }
            } else {
                div { class: "library-grid",
                    for game in favorites {
                        {
                            let g_sel = game.clone();
                            let g_fav = game.clone();
                            let g_play = game.clone();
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
                                            class: "card-fav-btn is-fav",
                                            title: "Remover dos favoritos",
                                            onclick: move |e| {
                                                e.stop_propagation();
                                                on_toggle_favorite.call(g_fav.clone());
                                            },
                                            Icon { name: "star", size: 14, fill: "currentColor".to_string() }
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
            }
        }
    }
}
