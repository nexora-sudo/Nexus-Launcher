use crate::format::filename_stem;
use crate::models::AddManualGameInput;
use crate::ui::icons::Icon;
use dioxus::prelude::*;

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
pub fn AddGameModal(
    on_close: EventHandler<()>,
    on_submit: EventHandler<AddManualGameInput>,
    external_error: Option<String>,
) -> Element {
    let mut executable_path = use_signal(String::new);
    let mut title = use_signal(String::new);
    let mut category = use_signal(|| "Ação".to_string());
    let mut cover_path = use_signal(String::new);
    let mut launch_args = use_signal(String::new);
    let mut local_error = use_signal(|| Option::<String>::None);

    let err_msg = local_error.read().clone().or(external_error);

    rsx! {
        div { class: "modal-backdrop", onclick: move |_| on_close.call(()),
            div {
                class: "modal-card",
                role: "dialog",
                "aria-modal": "true",
                "aria-labelledby": "add-game-title",
                onclick: move |e| e.stop_propagation(),

                div { class: "modal-header",
                    h3 { id: "add-game-title", "Adicionar Executável Manualmente" }
                    button {
                        r#type: "button",
                        class: "icon-btn-subtle",
                        "aria-label": "Fechar janela",
                        onclick: move |_| on_close.call(()),
                        Icon { name: "x", size: 16 }
                    }
                }

                form {
                    style: "display: flex; flex-direction: column; gap: 14px;",
                    onsubmit: move |e| {
                        e.prevent_default();
                        let exe = executable_path.read().trim().to_string();
                        if exe.is_empty() {
                            local_error.set(Some(
                                "Selecione ou informe o caminho de um arquivo .exe válido."
                                    .to_string(),
                            ));
                            return;
                        }
                        local_error.set(None);
                        let t_raw = title.read().trim().to_string();
                        let final_title = if t_raw.is_empty() {
                            filename_stem(&exe)
                        } else {
                            t_raw
                        };
                        let cov = cover_path.read().trim().to_string();
                        let args = launch_args.read().trim().to_string();
                        on_submit.call(AddManualGameInput {
                            title: final_title,
                            executable_path: exe,
                            category: Some(category.read().clone()),
                            cover_path: if cov.is_empty() { None } else { Some(cov) },
                            launch_args: if args.is_empty() { None } else { Some(args) },
                        });
                    },

                    div { class: "form-field",
                        label { r#for: "manual-exe-path", "Executável do jogo (.exe)" }
                        div { class: "form-input-row",
                            input {
                                id: "manual-exe-path",
                                r#type: "text",
                                class: "text-input",
                                placeholder: "Ex.: H:\\GTAVEnhanced\\GTA5_Enhanced.exe",
                                value: "{executable_path}",
                                oninput: move |e| {
                                    let val = e.value();
                                    if title.read().trim().is_empty()
                                        && val.to_ascii_lowercase().ends_with(".exe")
                                    {
                                        title.set(filename_stem(&val));
                                    }
                                    executable_path.set(val);
                                },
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
                                            let p = picked.to_string_lossy().to_string();
                                            if title.read().trim().is_empty() {
                                                title.set(filename_stem(&p));
                                            }
                                            executable_path.set(p);
                                            local_error.set(None);
                                        }
                                    });
                                },
                                Icon { name: "folder-open", size: 15 }
                                span { "Procurar" }
                            }
                        }
                    }

                    div { class: "form-field",
                        label { r#for: "manual-game-title", "Nome do jogo" }
                        input {
                            id: "manual-game-title",
                            r#type: "text",
                            class: "text-input",
                            placeholder: "Nome exibido na biblioteca",
                            value: "{title}",
                            oninput: move |e| title.set(e.value()),
                        }
                    }

                    div { class: "form-field",
                        label { r#for: "manual-game-category", "Categoria" }
                        select {
                            id: "manual-game-category",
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
                        label { r#for: "manual-game-cover", "Capa personalizada (opcional)" }
                        div { class: "form-input-row",
                            input {
                                id: "manual-game-cover",
                                r#type: "text",
                                class: "text-input",
                                placeholder: "Deixe vazio para buscar capa HD automaticamente",
                                value: "{cover_path}",
                                oninput: move |e| cover_path.set(e.value()),
                            }
                            button {
                                r#type: "button",
                                class: "glass-btn",
                                onclick: move |_| {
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
                                            cover_path.set(picked.to_string_lossy().to_string());
                                        }
                                    });
                                },
                                Icon { name: "image", size: 15 }
                                span { "Imagem" }
                            }
                        }
                    }

                    div { class: "form-field",
                        label { r#for: "manual-launch-args", "Argumentos de inicialização (opcional)" }
                        input {
                            id: "manual-launch-args",
                            r#type: "text",
                            class: "text-input",
                            placeholder: "Ex.: -fullscreen -novid",
                            value: "{launch_args}",
                            oninput: move |e| launch_args.set(e.value()),
                        }
                    }

                    if let Some(err) = err_msg {
                        div { class: "form-error", "{err}" }
                    }

                    div { class: "modal-actions",
                        button {
                            r#type: "button",
                            class: "glass-btn",
                            onclick: move |_| on_close.call(()),
                            "Cancelar"
                        }
                        button {
                            r#type: "submit",
                            class: "primary-btn primary-btn-sm",
                            Icon { name: "plus", size: 15 }
                            span { "Adicionar à Biblioteca" }
                        }
                    }
                }
            }
        }
    }
}
