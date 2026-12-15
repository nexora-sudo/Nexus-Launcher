use crate::format::{
    contains_ignore_case, format_bytes, format_playtime, format_session_clock, source_label,
};
use crate::models::Game;
use crate::ui::game_artwork::{ArtworkVariant, GameArtwork};
use crate::ui::icons::Icon;
use dioxus::prelude::*;
use std::sync::Arc;

#[component]
pub fn HomeView(
    games: ReadSignal<Vec<Arc<Game>>>,
    search_query: ReadSignal<String>,
    on_play_game: EventHandler<Arc<Game>>,
    on_select_game: EventHandler<Arc<Game>>,
    on_toggle_favorite: EventHandler<Arc<Game>>,
    on_open_add_modal: EventHandler<()>,
    on_scan_now: EventHandler<()>,
    on_go_to_library: EventHandler<()>,
    scanning: bool,
) -> Element {
    let summary_memo = use_memo(move || {
        let all = games.read();
        let q = search_query.read().trim().to_lowercase();
        let mut filtered: Vec<Arc<Game>> = if q.is_empty() {
            all.clone()
        } else {
            all.iter()
                .filter(|g| {
                    contains_ignore_case(&g.title, &q)
                        || contains_ignore_case(&g.category, &q)
                        || contains_ignore_case(&g.executable_name, &q)
                })
                .cloned()
                .collect()
        };

        filtered.sort_by(|a, b| {
            b.is_running
                .cmp(&a.is_running)
                .then_with(|| b.last_played.cmp(&a.last_played))
                .then_with(|| b.playtime_seconds.cmp(&a.playtime_seconds))
                .then_with(|| {
                    let a_art = u8::from(a.hero_path.is_some() || a.cover_path.is_some());
                    let b_art = u8::from(b.hero_path.is_some() || b.cover_path.is_some());
                    b_art.cmp(&a_art)
                })
                .then_with(|| b.size_bytes.cmp(&a.size_bytes))
        });

        let total_count = filtered.len();
        let installed_count = filtered.iter().filter(|g| g.is_installed).count();
        let total_seconds: u64 = filtered.iter().map(|g| g.playtime_seconds).sum();
        let featured = filtered.first().cloned();
        let continue_games: Vec<Arc<Game>> = filtered.into_iter().take(4).collect();
        (
            featured,
            continue_games,
            total_count,
            installed_count,
            total_seconds,
        )
    });

    let (featured_opt, continue_games, total_count, installed_count, total_seconds) =
        summary_memo.read().clone();

    let Some(featured) = featured_opt else {
        return rsx! {
            div { class: "empty-state", style: "margin-top: 32px;",
                div { class: "empty-icon-wrap",
                    Icon { name: "radar", size: 26 }
                }
                h3 { "Nenhum jogo detectado ainda" }
                p {
                    "O Nexus Game Hub lê somente jogos reais instalados no seu computador — sem títulos fictícios. Execute o scanner local ou adicione manualmente qualquer executável (.exe)."
                }
                div { style: "display: flex; gap: 10px; margin-top: 6px;",
                    button {
                        r#type: "button",
                        class: "primary-btn",
                        disabled: scanning,
                        onclick: move |_| on_scan_now.call(()),
                        Icon { name: "folder-search", size: 16 }
                        span { if scanning { "Escaneando PC..." } else { "Escanear Jogos no PC" } }
                    }
                    button {
                        r#type: "button",
                        class: "glass-btn",
                        onclick: move |_| on_open_add_modal.call(()),
                        Icon { name: "plus", size: 16 }
                        span { "Adicionar Executável (.exe)" }
                    }
                }
            }
        };
    };

    let featured_play = Arc::clone(&featured);
    let featured_sel = Arc::clone(&featured);

    rsx! {
        div {
            section {
                class: "hero-card",
                "aria-label": "Jogo em destaque: {featured.title}",
                div { style: "position: absolute; inset: 0;",
                    GameArtwork {
                        game: featured.clone(),
                        variant: ArtworkVariant::Hero,
                        class: "hero-bg-img".to_string(),
                    }
                }
                div { class: "hero-scrim" }

                if featured.is_running {
                    span { class: "hero-live-corner",
                        span { class: "pulse-dot", style: "background: #34d399;" }
                        "Jogando agora • {format_session_clock(featured.current_session_seconds)}"
                    }
                }

                div { class: "hero-content",
                    h1 { class: "hero-title", "{featured.title}" }

                    div { class: "hero-meta-line",
                        span { "{source_label(&featured.source)}" }
                        if let Some(ref drv) = featured.drive_letter {
                            span { "•" }
                            span { "Disco {drv}" }
                        }
                        span { "•" }
                        span { "{format_bytes(featured.size_bytes)}" }
                    }

                    div { class: "hero-actions",
                        button {
                            r#type: "button",
                            class: "primary-btn",
                            onclick: move |_| on_play_game.call(featured_play.clone()),
                            Icon { name: "play", size: 16, fill: "currentColor".to_string() }
                            span { if featured.is_running { "Abrir novamente" } else { "Jogar" } }
                        }

                        span { class: "hero-playtime",
                            Icon { name: "clock", size: 15 }
                            span { "{format_playtime(featured.playtime_seconds)}" }
                        }

                        button {
                            r#type: "button",
                            class: "hero-secondary-pill",
                            onclick: move |_| on_select_game.call(featured_sel.clone()),
                            "Detalhes"
                        }
                    }
                }
            }

            div { class: "section-heading",
                span { "Continuar Jogando" }
                button {
                    r#type: "button",
                    class: "section-link-btn",
                    onclick: move |_| on_go_to_library.call(()),
                    span { "Ver biblioteca ({total_count})" }
                    Icon { name: "arrow-right", size: 14 }
                }
            }

            div { class: "continue-grid",
                for game in continue_games {
                    {
                        let g_sel = game.clone();
                        let g_fav = game.clone();
                        let fav_cls = if game.is_favorite { "card-fav-btn is-fav" } else { "card-fav-btn" };
                        let star_fill = if game.is_favorite { "currentColor" } else { "none" };
                        rsx! {
                            article {
                                key: "{game.id}",
                                class: "continue-card",
                                onclick: move |_| on_select_game.call(g_sel.clone()),
                                div { class: "continue-art",
                                    GameArtwork {
                                        game: game.clone(),
                                        variant: ArtworkVariant::Header,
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
                                }
                                div { class: "continue-info",
                                    h3 { class: "continue-title", title: "{game.title}", "{game.title}" }
                                    div { class: "continue-meta",
                                        span { "{format_playtime(game.playtime_seconds)}" }
                                        span { "{source_label(&game.source)}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "ops-strip",
                div { class: "ops-facts",
                    span { class: "ops-fact",
                        "Biblioteca: "
                        strong { "{total_count}" }
                        if total_count == 1 { " jogo" } else { " jogos" }
                    }
                    span { class: "ops-fact",
                        "Instalados: "
                        strong { "{installed_count}" }
                    }
                    span { class: "ops-fact",
                        "Tempo total registrado: "
                        strong { "{format_playtime(total_seconds)}" }
                    }
                }

                div { style: "display: flex; gap: 8px;",
                    button {
                        r#type: "button",
                        class: "glass-btn",
                        onclick: move |_| on_open_add_modal.call(()),
                        Icon { name: "plus", size: 14 }
                        span { "Adicionar Jogo" }
                    }
                }
            }
        }
    }
}
