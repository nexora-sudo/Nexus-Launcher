use crate::format::format_bytes;
use crate::models::DiskInfo;
use crate::ui::icons::Icon;
use crate::ui::nexus_logo::NexusLogo;
use dioxus::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Home,
    Library,
    Installed,
    Favorites,
    Settings,
}

#[component]
pub fn Sidebar(
    active_tab: NavTab,
    on_select_tab: EventHandler<NavTab>,
    disks: Vec<DiskInfo>,
    on_refresh_disks: EventHandler<()>,
    refreshing_disks: bool,
    total_games: usize,
    installed_count: usize,
    favorites_count: usize,
    running_games_count: usize,
    active_game_title: Option<String>,
) -> Element {
    let spin_cls = if refreshing_disks { "spin" } else { "" };
    let tracker_cls = if running_games_count > 0 {
        "tracker-pill live"
    } else {
        "tracker-pill"
    };
    let tracker_label = if running_games_count > 0 {
        format!(
            "Jogando: {}",
            active_game_title.unwrap_or_else(|| format!("{} ativo(s)", running_games_count))
        )
    } else {
        "Monitor de horas ativo".to_string()
    };

    rsx! {
        aside { class: "nexus-sidebar", "aria-label": "Navegação principal",
            div {
                class: "sidebar-brand",
                onmousedown: move |_| {
                    dioxus::desktop::window().drag();
                },
                NexusLogo { size: 40 }
                div { class: "brand-text",
                    span { class: "brand-name", "Nexus" }
                    span { class: "brand-sub", "Game Hub" }
                }
            }

            nav { class: "sidebar-nav", "aria-label": "Abas principais",
                button {
                    r#type: "button",
                    class: if active_tab == NavTab::Home { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select_tab.call(NavTab::Home),
                    span { class: "nav-item-left",
                        Icon { name: "home", size: 18, stroke_width: 1.9 }
                        span { "Início" }
                    }
                }

                button {
                    r#type: "button",
                    class: if active_tab == NavTab::Library { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select_tab.call(NavTab::Library),
                    span { class: "nav-item-left",
                        Icon { name: "grid", size: 18, stroke_width: 1.9 }
                        span { "Biblioteca" }
                    }
                    span { class: "nav-count", "{total_games}" }
                }

                button {
                    r#type: "button",
                    class: if active_tab == NavTab::Installed { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select_tab.call(NavTab::Installed),
                    span { class: "nav-item-left",
                        Icon { name: "download", size: 18, stroke_width: 1.9 }
                        span { "Instalados" }
                    }
                    span { class: "nav-count", "{installed_count}" }
                }

                button {
                    r#type: "button",
                    class: if active_tab == NavTab::Favorites { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select_tab.call(NavTab::Favorites),
                    span { class: "nav-item-left",
                        Icon { name: "star", size: 18, stroke_width: 1.9 }
                        span { "Favoritos" }
                    }
                    span { class: "nav-count", "{favorites_count}" }
                }
            }

            section { class: "storage-panel", "aria-label": "Armazenamento local",
                div { class: "storage-header",
                    div { class: "storage-title",
                        Icon { name: "hard-drive", size: 15, stroke_width: 2.0 }
                        span { "Armazenamento" }
                    }
                    button {
                        r#type: "button",
                        class: "icon-btn-subtle",
                        onclick: move |_| on_refresh_disks.call(()),
                        title: "Atualizar leitura de SSDs e HDs",
                        "aria-label": "Atualizar discos",
                        Icon { name: "refresh", size: 13, class: spin_cls.to_string() }
                    }
                }

                div { class: "storage-list",
                    if disks.is_empty() {
                        div { style: "font-size: 0.78rem; color: var(--text-muted);",
                            "Lendo discos do Windows..."
                        }
                    } else {
                        for disk in disks {
                            {
                                let low_space = disk.used_percent >= 88.0;
                                let bar_scale = (disk.used_percent / 100.0).clamp(0.02, 1.0);
                                let free_str = format_bytes(disk.free_bytes);
                                let total_str = format_bytes(disk.total_bytes);
                                let tip = format!(
                                    "{} ({}) {} — Livre: {} de {} ({:.0}% usado)",
                                    disk.disk_type, disk.letter, disk.label, free_str, total_str, disk.used_percent
                                );
                                rsx! {
                                    div {
                                        key: "{disk.letter}",
                                        class: "disk-item",
                                        title: "{tip}",
                                        div { class: "disk-row-top",
                                            span { class: "disk-name",
                                                span { class: "disk-type-tag", "{disk.disk_type}" }
                                                span { "({disk.letter})" }
                                            }
                                            span { class: "disk-capacity-text", "{free_str} livre" }
                                        }
                                        div { class: "disk-bar-track",
                                            div {
                                                class: if low_space { "disk-bar-fill low-space" } else { "disk-bar-fill" },
                                                style: "transform: scaleX({bar_scale:.4});",
                                            }
                                        }
                                        div { class: "disk-sub-row",
                                            span { "{disk.label}" }
                                            span { "Total: {total_str}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "sidebar-footer",
                div {
                    class: "{tracker_cls}",
                    title: "Monitor de processos ativo em segundo plano — conta horas mesmo abrindo o jogo fora do Nexus",
                    span { class: "pulse-dot" }
                    span {
                        style: "overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
                        "{tracker_label}"
                    }
                }

                button {
                    r#type: "button",
                    class: if active_tab == NavTab::Settings { "nav-item active" } else { "nav-item" },
                    onclick: move |_| on_select_tab.call(NavTab::Settings),
                    span { class: "nav-item-left",
                        Icon { name: "settings", size: 18, stroke_width: 1.9 }
                        span { "Configurações" }
                    }
                }
            }
        }
    }
}
