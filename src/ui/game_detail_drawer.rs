use crate::format::{
    format_bytes, format_last_played, format_playtime, format_session_clock, source_label,
};
use crate::models::{Game, UpdateGameInput};
use crate::ui::game_artwork::{ArtworkVariant, GameArtwork};
use crate::ui::icons::Icon;
use dioxus::prelude::*;
use std::sync::Arc;

const CATEGORIES: &[&str] = &[
    "Ação",
    "Aventura",
    "RPG",
    "FPS",
    "Corrida",
    "Esportes",
    "Simulação",
    "Estratégia",
    "Multiplayer",
    "Indie",
    "Outros",
];

#[component]
pub fn GameDetailDrawer(
    game: Arc<Game>,
    on_close: EventHandler<()>,
    on_play: EventHandler<Arc<Game>>,
    on_toggle_favorite: EventHandler<Arc<Game>>,
    on_open_folder: EventHandler<Arc<Game>>,
    on_save: EventHandler<UpdateGameInput>,
    on_remove: EventHandler<Arc<Game>>,
    on_fetch_cover_online: EventHandler<Arc<Game>>,
    on_set_manual_cover: EventHandler<(Arc<Game>, String)>,
    on_clear_manual_cover: EventHandler<Arc<Game>>,
    fetching_cover: bool,
) -> Element {
    let mut tracked_id = use_signal(|| game.id.clone());
    let mut title = use_signal(|| game.title.clone());
    let mut category = use_signal(|| game.category.clone());
    let mut exe_path = use_signal(|| game.executable_path.clone());
    let mut launch_args = use_signal(|| game.launch_args.clone());

    if *tracked_id.read() != game.id {
        tracked_id.set(game.id.clone());
        title.set(game.title.clone());
        category.set(game.category.clone());
        exe_path.set(game.executable_path.clone());
        launch_args.set(game.launch_args.clone());
    }

    let cover_quality_text = if game.cover_path.is_some() {
        match (game.cover_width, game.cover_height) {
            (Some(w), Some(h)) => format!(
                "{} • {}×{} px",
                game.cover_source.as_deref().unwrap_or("Capa local"),
                w,
                h
            ),
            _ => game
                .cover_source
                .clone()
                .unwrap_or_else(|| "Capa local".to_string()),
        }
    } else {
        "Sem capa de alta resolução (fallback elegante ativo)".to_string()
    };

    let g_play = game.clone();
    let g_fav = game.clone();
    let g_dir = game.clone();
    let g_fetch = game.clone();
    let g_manual = game.clone();
    let g_clear = game.clone();
    let g_rem = game.clone();
    let g_save_id = game.id.clone();
    let g_fallback_title = game.title.clone();

    let star_color = if game.is_favorite {
        "var(--star-color)"
    } else {
        "currentColor"
    };
    let star_fill = if game.is_favorite {
        "var(--star-color)"
    } else {
        "none"
    };

    rsx! {
        div { class: "drawer-backdrop", onclick: move |_| on_close.call(()),
            aside {
                class: "drawer-panel",
                "aria-label": "Detalhes de {game.title}",
                onclick: move |e| e.stop_propagation(),

                div { class: "modal-header",
                    h3 { style: "margin: 0; font-size: 1.06rem;", "{game.title}" }
                    button {
                        r#type: "button",
                        class: "icon-btn-subtle",
                        "aria-label": "Fechar detalhes",
                        onclick: move |_| on_close.call(()),
                        Icon { name: "x", size: 16 }
                    }
                }

                div { class: "drawer-hero",
                    GameArtwork { game: game.clone(), variant: ArtworkVariant::Hero }
                    if game.is_running {
                        span { class: "card-running-pill",
                            span { class: "pulse-dot", style: "background: #34d399;" }
                            "Jogando • {format_session_clock(game.current_session_seconds)}"
                        }
                    }
                }

                div { style: "display: flex; gap: 8px; flex-wrap: wrap;",
                    button {
                        r#type: "button",
                        class: "primary-btn",
                        style: "flex: 1;",
                        onclick: move |_| on_play.call(g_play.clone()),
                        Icon { name: "play", size: 16, fill: "currentColor".to_string() }
                        span { if game.is_running { "Abrir novamente" } else { "Jogar agora" } }
                    }

                    button {
                        r#type: "button",
                        class: "glass-btn",
                        title: if game.is_favorite { "Remover favorito" } else { "Favoritar" },
                        onclick: move |_| on_toggle_favorite.call(g_fav.clone()),
                        Icon {
                            name: "star",
                            size: 15,
                            color: star_color.to_string(),
                            fill: star_fill.to_string(),
                        }
                        span { if game.is_favorite { "Favorito" } else { "Favoritar" } }
                    }

                    button {
                        r#type: "button",
                        class: "glass-btn",
                        title: "Abrir pasta no Windows Explorer",
                        onclick: move |_| on_open_folder.call(g_dir.clone()),
                        Icon { name: "folder-open", size: 15 }
                    }
                }

                div { class: "meta-grid",
                    div { class: "meta-box",
                        span { "Tempo Total Jogado" }
                        strong { "{format_playtime(game.playtime_seconds)}" }
                    }
                    div { class: "meta-box",
                        span { "Última Sessão" }
                        strong { "{format_last_played(game.last_played.as_deref())}" }
                    }
                    div { class: "meta-box",
                        span { "Tamanho em Disco" }
                        strong {
                            "{format_bytes(game.size_bytes)}"
                            if let Some(ref drv) = game.drive_letter {
                                " ({drv})"
                            }
                        }
                    }
                    div { class: "meta-box",
                        span { "Origem" }
                        strong { "{source_label(&game.source)}" }
                    }
                }

                div { class: "drawer-cover-box",
                    div { class: "drawer-cover-thumb",
                        GameArtwork { game: game.clone(), variant: ArtworkVariant::Cover }
                    }
                    div { class: "drawer-cover-info",
                        strong { "Capa da Biblioteca" }
                        span { class: "drawer-cover-meta", "{cover_quality_text}" }
                        div { class: "drawer-cover-actions",
                            button {
                                r#type: "button",
                                class: "glass-btn",
                                style: "height: 30px; padding: 0 10px; font-size: 0.76rem;",
                                disabled: fetching_cover,
                                onclick: move |_| on_fetch_cover_online.call(g_fetch.clone()),
                                Icon {
                                    name: "globe",
                                    size: 13,
                                    class: if fetching_cover { "spin".to_string() } else { String::new() },
                                }
                                span { if fetching_cover { "Buscando..." } else { "Buscar Online" } }
                            }

                            button {
                                r#type: "button",
                                class: "glass-btn",
                                style: "height: 30px; padding: 0 10px; font-size: 0.76rem;",
                                disabled: fetching_cover,
                                onclick: move |_| {
                                    let g_manual = g_manual.clone();
                                    spawn(async move {
                                        let picked = tokio::task::spawn_blocking(|| {
                                            rfd::FileDialog::new()
                                                .set_title("Selecionar imagem de capa")
                                                .add_filter(
                                                    "Imagens",
                                                    &["png", "jpg", "jpeg", "webp", "bmp"],
                                                )
                                                .pick_file()
                                        })
                                        .await
                                        .ok()
                                        .flatten();
                                        if let Some(picked) = picked {
                                            on_set_manual_cover.call((
                                                g_manual,
                                                picked.to_string_lossy().to_string(),
                                            ));
                                        }
                                    });
                                },
                                Icon { name: "image", size: 13 }
                                span { "Substituir" }
                            }

                            if game.manual_cover {
                                button {
                                    r#type: "button",
                                    class: "glass-btn",
                                    style: "height: 30px; padding: 0 10px; font-size: 0.76rem;",
                                    disabled: fetching_cover,
                                    title: "Remover substituição manual",
                                    onclick: move |_| on_clear_manual_cover.call(g_clear.clone()),
                                    Icon { name: "rotate-ccw", size: 13 }
                                }
                            }
                        }
                    }
                }

                div { class: "form-field",
                    label { r#for: "edit-title", "Nome exibido" }
                    input {
                        id: "edit-title",
                        r#type: "text",
                        class: "text-input",
                        value: "{title}",
                        oninput: move |e| title.set(e.value()),
                    }
                }

                div { class: "form-field",
                    label { r#for: "edit-category", "Categoria" }
                    select {
                        id: "edit-category",
                        class: "glass-select",
                        style: "height: 38px;",
                        value: "{category}",
                        onchange: move |e| category.set(e.value()),
                        for c in CATEGORIES {
                            option { key: "{c}", value: "{c}", "{c}" }
                        }
                    }
                }

                div { class: "form-field",
                    label { r#for: "edit-exe", "Executável monitorado" }
                    div { class: "form-input-row",
                        input {
                            id: "edit-exe",
                            r#type: "text",
                            class: "text-input",
                            value: "{exe_path}",
                            oninput: move |e| exe_path.set(e.value()),
                        }
                        button {
                            r#type: "button",
                            class: "glass-btn",
                            onclick: move |_| {
                                spawn(async move {
                                    let picked = tokio::task::spawn_blocking(|| {
                                        rfd::FileDialog::new()
                                            .set_title("Selecionar executável do jogo")
                                            .add_filter(
                                                "Executáveis Windows",
                                                &["exe", "bat", "cmd", "lnk"],
                                            )
                                            .pick_file()
                                    })
                                    .await
                                    .ok()
                                    .flatten();
                                    if let Some(picked) = picked {
                                        exe_path.set(picked.to_string_lossy().to_string());
                                    }
                                });
                            },
                            Icon { name: "folder-open", size: 14 }
                        }
                    }
                }

                div { class: "form-field",
                    label { r#for: "edit-args", "Argumentos de inicialização" }
                    input {
                        id: "edit-args",
                        r#type: "text",
                        class: "text-input",
                        placeholder: "Ex.: -windowed",
                        value: "{launch_args}",
                        oninput: move |e| launch_args.set(e.value()),
                    }
                }

                if !game.match_executables.is_empty() {
                    div { class: "form-field",
                        label { "Processos rastreados automaticamente" }
                        div { class: "code-path", "{game.match_executables.join(\", \")}" }
                    }
                }

                div {
                    style: "display: flex; justify-content: space-between; align-items: center; gap: 10px; margin-top: 6px;",
                    button {
                        r#type: "button",
                        class: "danger-btn",
                        onclick: move |_| on_remove.call(g_rem.clone()),
                        Icon { name: "trash", size: 14 }
                        span { "Remover" }
                    }

                    button {
                        r#type: "button",
                        class: "primary-btn primary-btn-sm",
                        onclick: move |_| {
                            let t = title.read().trim().to_string();
                            on_save.call(UpdateGameInput {
                                id: g_save_id.clone(),
                                title: Some(if t.is_empty() { g_fallback_title.clone() } else { t }),
                                executable_path: Some(exe_path.read().trim().to_string()),
                                category: Some(category.read().clone()),
                                cover_path: None,
                                hero_path: None,
                                launch_args: Some(launch_args.read().clone()),
                                is_favorite: None,
                            });
                        },
                        Icon { name: "save", size: 14 }
                        span { "Salvar Alterações" }
                    }
                }
            }
        }
    }
}
