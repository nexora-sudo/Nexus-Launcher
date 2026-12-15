use crate::format::{format_bytes, format_local_datetime, format_playtime, source_label};
use crate::models::{
    AppSettings, CoverCacheStats, CoverSyncProgressPayload, Game, InterfaceSettings,
};
use crate::theme_engine::{cover_aspect_to_css, ACCENT_SWATCHES, SURFACE_PRESETS};
use crate::ui::game_artwork::{ArtworkVariant, GameArtwork};
use crate::ui::icons::Icon;
use dioxus::prelude::*;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    General,
    Interface,
    Games,
    Monitor,
    About,
}

const COVER_ASPECT_OPTIONS: &[(&str, &str, &str)] = &[
    ("2:3", "2:3 Retrato HD", "Padrão 600×900 / 1000×1500"),
    ("3:4", "3:4 Clássico", "Capa vertical compacta"),
    ("16:9", "16:9 Widescreen", "Banner horizontal"),
    ("1:1", "1:1 Quadrado", "Box art simétrica"),
];

#[component]
fn SwitchControl(checked: bool, on_change: EventHandler<bool>, aria_label: String) -> Element {
    rsx! {
        button {
            r#type: "button",
            role: "switch",
            "aria-checked": if checked { "true" } else { "false" },
            "aria-label": "{aria_label}",
            class: if checked { "nexus-switch checked" } else { "nexus-switch" },
            onclick: move |_| on_change.call(!checked),
            span { class: "nexus-switch-thumb" }
        }
    }
}

#[component]
pub fn SettingsView(
    settings: AppSettings,
    on_update_settings: EventHandler<AppSettings>,
    on_scan_now: EventHandler<()>,
    on_fetch_missing_covers: EventHandler<bool>,
    on_clear_cache: EventHandler<()>,
    on_save_sgdb_key: EventHandler<String>,
    on_open_data_folder: EventHandler<()>,
    on_refresh_cache_stats: EventHandler<()>,
    on_check_updates: EventHandler<()>,
    on_simulate_update: Option<EventHandler<()>>,
    checking_updates: bool,
    scanning: bool,
    clearing_cache: bool,
    cover_sync: Option<CoverSyncProgressPayload>,
    cache_stats: Option<CoverCacheStats>,
    last_scan_at: Option<String>,
    data_path: String,
    games: ReadSignal<Vec<Arc<Game>>>,
    initial_section: SettingsSection,
    on_notify: EventHandler<(String, bool)>,
) -> Element {
    let mut section = use_signal(|| initial_section);
    let mut manual_dir = use_signal(String::new);
    let mut sgdb_key_input = use_signal(String::new);
    let mut session_baseline = use_signal(|| settings.interface.clone());

    let cur_sec = *section.read();
    let iface = &settings.interface;
    let def_iface = InterfaceSettings::default();
    let has_changes_from_default = cur_sec == SettingsSection::Interface && *iface != def_iface;

    // Lazy per-section derived state (skip work for inactive settings panels)
    let games_guard = games.read();
    let preview_game = if cur_sec == SettingsSection::Interface {
        games_guard
            .iter()
            .find(|g| g.cover_path.is_some())
            .or_else(|| games_guard.first())
            .cloned()
    } else {
        None
    };

    let (running_summary, has_running_games) = if cur_sec == SettingsSection::Monitor {
        let summary = games_guard
            .iter()
            .filter(|g| g.is_running)
            .map(|g| format!("{} ({})", g.title, g.executable_name))
            .collect::<Vec<_>>()
            .join(", ");
        let any = !summary.is_empty();
        (summary, any)
    } else {
        (String::new(), false)
    };
    let games_count = games_guard.len();
    drop(games_guard);

    let preview_width = ((iface.card_size_px as f64 * 0.84).round() as u32).clamp(132, 200);
    let preview_aspect = cover_aspect_to_css(&iface.cover_aspect);
    let opacity_pct = (iface.glass_opacity * 100.0).round() as u32;
    let mode_label = match iface.theme_mode.as_str() {
        "auto" => "Automático",
        "light" => "Claro",
        _ => "Escuro",
    };

    let sync_in_progress = cover_sync.as_ref().map(|c| c.in_progress).unwrap_or(false);
    let cur_iface_for_btn = iface.clone();

    rsx! {
        div {
            div { class: "view-header",
                div { class: "view-title-group",
                    h1 { class: "view-title",
                        Icon { name: "settings", size: 23 }
                        span { "Configurações" }
                    }
                    p { class: "view-subtitle",
                        "Personalize tema Liquid Glass, cores, capas em alta resolução, bibliotecas e contador de horas"
                    }
                }
            }

            div { class: "settings-layout",
                nav { class: "settings-nav", "aria-label": "Categorias de configurações",
                    button {
                        r#type: "button",
                        class: if cur_sec == SettingsSection::General { "settings-nav-btn active" } else { "settings-nav-btn" },
                        onclick: move |_| section.set(SettingsSection::General),
                        Icon { name: "sliders", size: 16 }
                        span { "Geral" }
                    }
                    button {
                        r#type: "button",
                        class: if cur_sec == SettingsSection::Interface { "settings-nav-btn active" } else { "settings-nav-btn" },
                        onclick: {
                            let cur_if = cur_iface_for_btn.clone();
                            move |_| {
                                session_baseline.set(cur_if.clone());
                                section.set(SettingsSection::Interface);
                            }
                        },
                        Icon { name: "palette", size: 16 }
                        span { "Interface" }
                    }
                    button {
                        r#type: "button",
                        class: if cur_sec == SettingsSection::Games { "settings-nav-btn active" } else { "settings-nav-btn" },
                        onclick: move |_| {
                            on_refresh_cache_stats.call(());
                            section.set(SettingsSection::Games);
                        },
                        Icon { name: "gamepad", size: 16 }
                        span { "Jogos e Capas" }
                    }
                    button {
                        r#type: "button",
                        class: if cur_sec == SettingsSection::Monitor { "settings-nav-btn active" } else { "settings-nav-btn" },
                        onclick: move |_| section.set(SettingsSection::Monitor),
                        Icon { name: "activity", size: 16 }
                        span { "Monitoramento" }
                    }
                    button {
                        r#type: "button",
                        class: if cur_sec == SettingsSection::About { "settings-nav-btn active" } else { "settings-nav-btn" },
                        onclick: move |_| section.set(SettingsSection::About),
                        Icon { name: "info", size: 16 }
                        span { "Sobre" }
                    }
                }

                section { class: "settings-panel", "aria-live": "polite",
                    if cur_sec == SettingsSection::General {
                        {
                            let s_for_switch1 = settings.clone();
                            let s_for_switch2 = settings.clone();
                            let s_for_switch3 = settings.clone();
                            let s_for_auto_updates = settings.clone();
                            let s_for_lang = settings.clone();
                            let s_for_theme_sel = settings.clone();
                            rsx! {
                        h2 { class: "settings-section-title", "Geral" }

                        div { class: "setting-row",
                            div { class: "setting-label",
                                strong { "Iniciar com o Windows" }
                                span {
                                    "Registra o Nexus Game Hub na inicialização do usuário (HKCU\\...\\Run) para monitorar horas desde o boot."
                                }
                            }
                            SwitchControl {
                                checked: settings.start_with_windows,
                                aria_label: "Iniciar com o Windows".to_string(),
                                on_change: move |v| {
                                    let mut next = s_for_switch1.clone();
                                    next.start_with_windows = v;
                                    on_update_settings.call(next);
                                },
                            }
                        }

                        div { class: "setting-row",
                            div { class: "setting-label",
                                strong { "Minimizar para a bandeja" }
                                span {
                                    "Ao clicar no botão fechar, mantém o Nexus rodando na bandeja do Windows para continuar contando o tempo de jogo."
                                }
                            }
                            SwitchControl {
                                checked: settings.minimize_to_tray,
                                aria_label: "Minimizar para a bandeja".to_string(),
                                on_change: move |v| {
                                    let mut next = s_for_switch2.clone();
                                    next.minimize_to_tray = v;
                                    on_update_settings.call(next);
                                },
                            }
                        }

                        div { class: "setting-row",
                            div { class: "setting-label",
                                strong { "Detectar jogos automaticamente" }
                                span {
                                    "Escaneia Steam, Xbox, Epic, GOG, Ubisoft, Rockstar e pastas locais ao abrir o Nexus Game Hub."
                                }
                            }
                            SwitchControl {
                                checked: settings.auto_scan_on_startup,
                                aria_label: "Detectar jogos automaticamente".to_string(),
                                on_change: move |v| {
                                    let mut next = s_for_switch3.clone();
                                    next.auto_scan_on_startup = v;
                                    on_update_settings.call(next);
                                },
                            }
                        }

                        div { class: "setting-row",
                            div { class: "setting-label",
                                strong { "Verificar atualizações automaticamente (24h)" }
                                span {
                                    "Consulta o GitHub Releases (nexora-sudo/Nexus-Launcher) a cada 24 horas e avisa quando há nova versão."
                                }
                            }
                            SwitchControl {
                                checked: settings.auto_check_updates,
                                aria_label: "Verificar atualizações automaticamente a cada 24 horas".to_string(),
                                on_change: move |v| {
                                    let mut next = s_for_auto_updates.clone();
                                    next.auto_check_updates = v;
                                    on_update_settings.call(next);
                                },
                            }
                        }

                        div { class: "setting-row",
                            div { class: "setting-label",
                                strong { "Idioma" }
                                span { "Idioma da interface do aplicativo." }
                            }
                            select {
                                class: "glass-select",
                                value: "{settings.language}",
                                "aria-label": "Idioma",
                                onchange: move |e| {
                                    let mut next = s_for_lang.clone();
                                    next.language = e.value();
                                    on_update_settings.call(next);
                                },
                                option { value: "pt-BR", "Português (Brasil)" }
                            }
                        }

                        div { class: "setting-row",
                            div { class: "setting-label",
                                strong { "Modo de Tema" }
                                span {
                                    "Alterne entre escuro, claro ou automático acompanhando o tema do Windows."
                                }
                            }
                            select {
                                class: "glass-select",
                                value: "{iface.theme_mode}",
                                "aria-label": "Modo de tema visual",
                                onchange: move |e| {
                                    let val = e.value();
                                    let mut next = s_for_theme_sel.clone();
                                    next.theme = val.clone();
                                    next.interface.theme_mode = val;
                                    on_update_settings.call(next);
                                },
                                option { value: "dark", "Escuro (Liquid Glass)" }
                                option { value: "light", "Claro (Liquid Glass)" }
                                option { value: "auto", "Automático (Sistema Windows)" }
                            }
                        }
                            }
                        }
                    }

                    if cur_sec == SettingsSection::Interface {
                        {
                            let s_for_revert = settings.clone();
                            let s_for_restore = settings.clone();
                            let s_for_custom_surf = settings.clone();
                            let s_for_custom_surf_click = settings.clone();
                            let s_for_accent_pick = settings.clone();
                            let s_for_opacity = settings.clone();
                            let s_for_blur = settings.clone();
                            let s_for_radius = settings.clone();
                            let s_for_font = settings.clone();
                            let s_for_card = settings.clone();
                            rsx! {
                        div { class: "interface-studio",
                            div { class: "studio-header-row",
                                div {
                                    h2 { class: "settings-section-title", "Personalização Liquid Glass" }
                                    p { class: "studio-desc",
                                        "Todas as alterações são aplicadas instantaneamente em todas as abas e salvas automaticamente no seu PC."
                                    }
                                }
                                div { class: "studio-header-actions",
                                    button {
                                        r#type: "button",
                                        class: "glass-btn",
                                        title: "Desfazer alterações feitas desde que você abriu este painel",
                                        onclick: move |_| {
                                            let base = session_baseline.read().clone();
                                            let mut next = s_for_revert.clone();
                                            next.theme = base.theme_mode.clone();
                                            next.interface = base;
                                            on_update_settings.call(next);
                                            on_notify.call(("Alterações desta sessão revertidas.".to_string(), false));
                                        },
                                        Icon { name: "undo", size: 14 }
                                        span { "Reverter" }
                                    }
                                    button {
                                        r#type: "button",
                                        class: "glass-btn",
                                        disabled: !has_changes_from_default,
                                        title: "Restaurar estilo Liquid Glass Azul padrão",
                                        onclick: move |_| {
                                            let def = InterfaceSettings::default();
                                            let mut next = s_for_restore.clone();
                                            next.theme = def.theme_mode.clone();
                                            next.interface = def;
                                            on_update_settings.call(next);
                                            on_notify.call((
                                                "Personalização da interface restaurada para o padrão Liquid Glass Azul.".to_string(),
                                                false,
                                            ));
                                        },
                                        Icon { name: "rotate-ccw", size: 14 }
                                        span { "Restaurar Padrões" }
                                    }
                                }
                            }

                            // Live preview box using a real game from user's library
                            div { class: "studio-preview-box", "aria-label": "Pré-visualização em tempo real",
                                div { class: "studio-preview-card-wrap",
                                    div {
                                        class: "studio-preview-game-card",
                                        style: "width: {preview_width}px;",
                                        div {
                                            class: "studio-preview-poster",
                                            style: "aspect-ratio: {preview_aspect};",
                                            if let Some(ref pg) = preview_game {
                                                GameArtwork { game: pg.clone(), variant: ArtworkVariant::Cover }
                                            } else {
                                                div { class: "artwork-fallback",
                                                    div { class: "artwork-monogram", "NX" }
                                                }
                                            }
                                        }
                                        div { class: "game-card-body",
                                            h4 { class: "game-card-title",
                                                if let Some(ref pg) = preview_game {
                                                    "{pg.title}"
                                                } else {
                                                    "Pré-visualização"
                                                }
                                            }
                                            div { class: "game-card-sub",
                                                span {
                                                    if let Some(ref pg) = preview_game {
                                                        "{format_playtime(pg.playtime_seconds)}"
                                                    } else {
                                                        "0 min"
                                                    }
                                                }
                                                span {
                                                    if let Some(ref pg) = preview_game {
                                                        "{source_label(&pg.source)}"
                                                    } else {
                                                        "Nexus"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                div { class: "studio-preview-controls",
                                    div { class: "studio-preview-heading", "Pré-visualização Instantânea" }
                                    p { class: "studio-preview-caption",
                                        "Modo " strong { "{mode_label}" }
                                        " • Proporção " strong { "{iface.cover_aspect}" }
                                        " • Fonte " strong { "{iface.font_scale_pct}%" }
                                        " • Cartão " strong { "{iface.card_size_px}px" }
                                    }
                                    div { class: "studio-preview-btns",
                                        button { r#type: "button", class: "primary-btn primary-btn-sm", tabindex: "-1",
                                            Icon { name: "play", size: 13, fill: "currentColor".to_string() }
                                            span { "Botão Primário" }
                                        }
                                        button { r#type: "button", class: "glass-btn", tabindex: "-1",
                                            "Vidro {opacity_pct}% • {iface.glass_blur_px}px blur"
                                        }
                                    }
                                    div { class: "disk-bar-track", style: "max-width: 260px;",
                                        div { class: "disk-bar-fill", style: "transform: scaleX(0.68);" }
                                    }
                                }
                            }

                            // 1. Theme Mode
                            div { class: "studio-group",
                                div { class: "studio-group-label",
                                    strong { "Modo de Aparência" }
                                    span { "Escolha entre modo escuro, claro ou sincronizado com o Windows." }
                                }
                                div { class: "mode-cards",
                                    for (id, label, sub, icon_name) in [
                                        ("dark", "Escuro", "Vidro oceânico noturno", "moon"),
                                        ("light", "Claro", "Vidro glaciar luminoso", "sun"),
                                        ("auto", "Automático", "Segue o tema do Windows", "monitor"),
                                    ] {
                                        {
                                            let s_mode = settings.clone();
                                            let active = iface.theme_mode == id;
                                            rsx! {
                                                button {
                                                    key: "{id}",
                                                    r#type: "button",
                                                    class: if active { "mode-card active" } else { "mode-card" },
                                                    onclick: move |_| {
                                                        let mut next = s_mode.clone();
                                                        next.theme = id.to_string();
                                                        next.interface.theme_mode = id.to_string();
                                                        on_update_settings.call(next);
                                                    },
                                                    Icon { name: icon_name, size: 18 }
                                                    div {
                                                        strong { "{label}" }
                                                        span { "{sub}" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // 2. Surface Palette
                            div { class: "studio-group",
                                div { class: "studio-group-label",
                                    strong { "Cores da Interface (Superfície Liquid Glass)" }
                                    span { "Define a tonalidade atmosférica de fundo e dos painéis translúcidos." }
                                }
                                div { class: "surface-preset-grid",
                                    for preset in SURFACE_PRESETS {
                                        {
                                            let s_pre = settings.clone();
                                            let pid = preset.id;
                                            let active = iface.surface_preset == pid;
                                            let bg_grad = format!(
                                                "background: linear-gradient(135deg, rgb({},{},{}), {});",
                                                preset.dark_surface[0],
                                                preset.dark_surface[1],
                                                preset.dark_surface[2],
                                                preset.ambient_dark[0]
                                            );
                                            rsx! {
                                                button {
                                                    key: "{pid}",
                                                    r#type: "button",
                                                    class: if active { "surface-preset-card active" } else { "surface-preset-card" },
                                                    onclick: move |_| {
                                                        let mut next = s_pre.clone();
                                                        next.interface.surface_preset = pid.to_string();
                                                        on_update_settings.call(next);
                                                    },
                                                    span { class: "surface-swatch-dot", style: "{bg_grad}" }
                                                    div {
                                                        strong { "{preset.name}" }
                                                        span { "{preset.description}" }
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    div {
                                        class: if iface.surface_preset == "custom" {
                                            "surface-preset-card custom-surface-tile active"
                                        } else {
                                            "surface-preset-card custom-surface-tile"
                                        },
                                        input {
                                            r#type: "color",
                                            class: "color-picker-input",
                                            value: "{iface.custom_surface_color}",
                                            "aria-label": "Escolher cor personalizada da interface",
                                            oninput: move |e| {
                                                let mut next = s_for_custom_surf.clone();
                                                next.interface.surface_preset = "custom".to_string();
                                                next.interface.custom_surface_color = e.value();
                                                on_update_settings.call(next);
                                            },
                                        }
                                        div {
                                            style: "cursor: pointer;",
                                            onclick: move |_| {
                                                let mut next = s_for_custom_surf_click.clone();
                                                next.interface.surface_preset = "custom".to_string();
                                                on_update_settings.call(next);
                                            },
                                            strong { "Personalizado" }
                                            span { "{iface.custom_surface_color.to_uppercase()}" }
                                        }
                                    }
                                }
                            }

                            // 3. Accent Swatches
                            div { class: "studio-group",
                                div { class: "studio-group-label",
                                    strong { "Cor de Destaque" }
                                    span {
                                        "Aplicada em botões principais, aba ativa, filtros e barras de armazenamento com contraste automático."
                                    }
                                }
                                div { class: "accent-swatch-row",
                                    for sw in ACCENT_SWATCHES {
                                        {
                                            let s_sw = settings.clone();
                                            let hex = sw.hex;
                                            let selected = iface.accent_color.eq_ignore_ascii_case(hex);
                                            rsx! {
                                                button {
                                                    key: "{sw.id}",
                                                    r#type: "button",
                                                    class: if selected { "accent-swatch-btn active" } else { "accent-swatch-btn" },
                                                    style: "background-color: {hex};",
                                                    title: "{sw.name} ({hex})",
                                                    "aria-label": "Cor de destaque {sw.name}",
                                                    onclick: move |_| {
                                                        let mut next = s_sw.clone();
                                                        next.interface.accent_color = hex.to_string();
                                                        on_update_settings.call(next);
                                                    },
                                                    if selected {
                                                        Icon { name: "check", size: 14, color: "#ffffff".to_string(), stroke_width: 2.6 }
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    label { class: "custom-accent-picker", title: "Escolher qualquer cor de destaque",
                                        input {
                                            r#type: "color",
                                            class: "color-picker-input",
                                            value: "{iface.accent_color}",
                                            oninput: move |e| {
                                                let mut next = s_for_accent_pick.clone();
                                                next.interface.accent_color = e.value();
                                                on_update_settings.call(next);
                                            },
                                        }
                                        span { "{iface.accent_color.to_uppercase()}" }
                                    }
                                }
                            }

                            // 4. Sliders
                            div { class: "studio-sliders-grid",
                                div { class: "slider-control",
                                    div { class: "slider-header",
                                        label { r#for: "slider-opacity", "Opacidade dos painéis de vidro" }
                                        span { class: "slider-value", "{opacity_pct}%" }
                                    }
                                    input {
                                        id: "slider-opacity",
                                        r#type: "range",
                                        min: "25",
                                        max: "90",
                                        step: "1",
                                        value: "{opacity_pct}",
                                        oninput: move |e| {
                                            if let Ok(v) = e.value().parse::<f64>() {
                                                let mut next = s_for_opacity.clone();
                                                next.interface.glass_opacity = v / 100.0;
                                                on_update_settings.call(next);
                                            }
                                        },
                                    }
                                }

                                div { class: "slider-control",
                                    div { class: "slider-header",
                                        label { r#for: "slider-blur", "Intensidade do desfoque (Blur)" }
                                        span { class: "slider-value", "{iface.glass_blur_px} px" }
                                    }
                                    input {
                                        id: "slider-blur",
                                        r#type: "range",
                                        min: "6",
                                        max: "32",
                                        step: "1",
                                        value: "{iface.glass_blur_px}",
                                        oninput: move |e| {
                                            if let Ok(v) = e.value().parse::<u32>() {
                                                let mut next = s_for_blur.clone();
                                                next.interface.glass_blur_px = v;
                                                on_update_settings.call(next);
                                            }
                                        },
                                    }
                                }

                                div { class: "slider-control",
                                    div { class: "slider-header",
                                        label { r#for: "slider-radius", "Arredondamento dos elementos" }
                                        span { class: "slider-value", "{iface.border_radius_px} px" }
                                    }
                                    input {
                                        id: "slider-radius",
                                        r#type: "range",
                                        min: "4",
                                        max: "24",
                                        step: "1",
                                        value: "{iface.border_radius_px}",
                                        oninput: move |e| {
                                            if let Ok(v) = e.value().parse::<u32>() {
                                                let mut next = s_for_radius.clone();
                                                next.interface.border_radius_px = v;
                                                on_update_settings.call(next);
                                            }
                                        },
                                    }
                                }

                                div { class: "slider-control",
                                    div { class: "slider-header",
                                        label { r#for: "slider-font", "Tamanho das fontes" }
                                        span { class: "slider-value", "{iface.font_scale_pct}%" }
                                    }
                                    input {
                                        id: "slider-font",
                                        r#type: "range",
                                        min: "85",
                                        max: "120",
                                        step: "1",
                                        value: "{iface.font_scale_pct}",
                                        oninput: move |e| {
                                            if let Ok(v) = e.value().parse::<u32>() {
                                                let mut next = s_for_font.clone();
                                                next.interface.font_scale_pct = v;
                                                on_update_settings.call(next);
                                            }
                                        },
                                    }
                                }

                                div { class: "slider-control", style: "grid-column: 1 / -1;",
                                    div { class: "slider-header",
                                        label { r#for: "slider-card-size", "Tamanho dos cartões na Biblioteca e Favoritos" }
                                        span { class: "slider-value", "{iface.card_size_px} px" }
                                    }
                                    input {
                                        id: "slider-card-size",
                                        r#type: "range",
                                        min: "145",
                                        max: "240",
                                        step: "2",
                                        value: "{iface.card_size_px}",
                                        oninput: move |e| {
                                            if let Ok(v) = e.value().parse::<u32>() {
                                                let mut next = s_for_card.clone();
                                                next.interface.card_size_px = v;
                                                on_update_settings.call(next);
                                            }
                                        },
                                    }
                                }
                            }

                            // 5. Cover Aspect Ratio
                            div { class: "studio-group",
                                div { class: "studio-group-label",
                                    strong { "Dimensões e Proporção das Capas" }
                                    span {
                                        "As capas são enquadradas sem distorção (object-fit: cover). Padrão recomendado: 2:3 (600×900 / 1000×1500)."
                                    }
                                }
                                div { class: "aspect-cards",
                                    for (id, label, desc) in COVER_ASPECT_OPTIONS {
                                        {
                                            let s_asp = settings.clone();
                                            let aid = *id;
                                            let active = iface.cover_aspect == aid;
                                            rsx! {
                                                button {
                                                    key: "{aid}",
                                                    r#type: "button",
                                                    class: if active { "aspect-card active" } else { "aspect-card" },
                                                    onclick: move |_| {
                                                        let mut next = s_asp.clone();
                                                        next.interface.cover_aspect = aid.to_string();
                                                        on_update_settings.call(next);
                                                    },
                                                    strong { "{label}" }
                                                    span { "{desc}" }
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

                    if cur_sec == SettingsSection::Games {
                        {
                            let s_for_auto_covers = settings.clone();
                            let s_for_hide_tools = settings.clone();
                            let s_for_browse_dir = settings.clone();
                            let s_for_add_dir = settings.clone();
                            let s_for_add_dir_key = settings.clone();
                            rsx! {
                        h2 { class: "settings-section-title", "Jogos, Scanner e Capas em Alta Resolução" }

                        div { class: "setting-row",
                            div { class: "setting-label",
                                strong { "Buscar capas de alta resolução automaticamente" }
                                span {
                                    "Consulta APIs oficiais (Microsoft Store DisplayCatalog 1440×2160, Steam Store CDN 600×900 e SteamGridDB opcional) com validação mínima de 600×900 px e cache local."
                                }
                            }
                            SwitchControl {
                                checked: settings.auto_fetch_covers,
                                aria_label: "Buscar capas de alta resolução automaticamente".to_string(),
                                on_change: move |v| {
                                    let mut next = s_for_auto_covers.clone();
                                    next.auto_fetch_covers = v;
                                    on_update_settings.call(next);
                                },
                            }
                        }

                        div { class: "setting-row",
                            div { class: "setting-label",
                                strong { "Atualizar capas da biblioteca agora" }
                                span {
                                    if let Some(ref prog) = cover_sync {
                                        if prog.in_progress {
                                            "Sincronizando capas: {prog.completed} de {prog.total} ({prog.updated} atualizada(s))..."
                                        } else if let Some(ref stats) = cache_stats {
                                            "Cache local: {stats.cached_files} imagem(ns) ({format_bytes(stats.total_bytes)}) em {stats.cache_dir}"
                                        } else {
                                            "Baixa capas faltantes ou atualiza capas pequenas para alta resolução."
                                        }
                                    } else if let Some(ref stats) = cache_stats {
                                        "Cache local: {stats.cached_files} imagem(ns) ({format_bytes(stats.total_bytes)}) em {stats.cache_dir}"
                                    } else {
                                        "Baixa capas faltantes ou atualiza capas pequenas para alta resolução."
                                    }
                                }
                            }
                            div { style: "display: flex; gap: 8px; flex-shrink: 0;",
                                button {
                                    r#type: "button",
                                    class: "glass-btn",
                                    disabled: clearing_cache,
                                    title: "Limpar cache automático (mantém capas substituídas manualmente)",
                                    onclick: move |_| on_clear_cache.call(()),
                                    Icon { name: "trash", size: 14 }
                                    span { "Limpar Cache" }
                                }
                                button {
                                    r#type: "button",
                                    class: "primary-btn primary-btn-sm",
                                    disabled: sync_in_progress,
                                    onclick: move |_| on_fetch_missing_covers.call(true),
                                    Icon {
                                        name: "globe",
                                        size: 14,
                                        class: if sync_in_progress { "spin".to_string() } else { String::new() },
                                    }
                                    span { if sync_in_progress { "Buscando..." } else { "Buscar Capas" } }
                                }
                            }
                        }

                        div { class: "setting-row", style: "flex-direction: column; align-items: stretch;",
                            div { class: "setting-label",
                                strong { "Chave de API SteamGridDB (Opcional)" }
                                span {
                                    "Fonte complementar opcional para capas personalizadas. A chave é armazenada exclusivamente no backend Rust local. "
                                    if cache_stats.as_ref().map(|s| s.has_steamgriddb_key).unwrap_or(false) {
                                        "Status: chave configurada."
                                    } else {
                                        "Status: usando Microsoft Store + Steam CDN (sem necessidade de chave)."
                                    }
                                }
                            }
                            div { class: "form-input-row", style: "margin-top: 8px;",
                                input {
                                    r#type: "password",
                                    class: "text-input",
                                    placeholder: if cache_stats.as_ref().map(|s| s.has_steamgriddb_key).unwrap_or(false) {
                                        "Digite uma nova chave ou deixe vazio e salve para remover"
                                    } else {
                                        "Cole sua chave pessoal da API SteamGridDB (opcional)"
                                    },
                                    value: "{sgdb_key_input}",
                                    oninput: move |e| sgdb_key_input.set(e.value()),
                                }
                                button {
                                    r#type: "button",
                                    class: "glass-btn",
                                    onclick: move |_| {
                                        let key = sgdb_key_input.read().clone();
                                        sgdb_key_input.set(String::new());
                                        on_save_sgdb_key.call(key);
                                    },
                                    Icon { name: "key", size: 14 }
                                    span { "Salvar Chave" }
                                }
                            }
                        }

                        div { class: "setting-row",
                            div { class: "setting-label",
                                strong { "Ocultar ferramentas e trilhas sonoras da Steam" }
                                span {
                                    "Filtra redistribuíveis, ferramentas (como Blender/Godot) e OSTs para manter apenas jogos jogáveis."
                                }
                            }
                            SwitchControl {
                                checked: settings.hide_tools_and_soundtracks,
                                aria_label: "Ocultar ferramentas e trilhas sonoras".to_string(),
                                on_change: move |v| {
                                    let mut next = s_for_hide_tools.clone();
                                    next.hide_tools_and_soundtracks = v;
                                    on_update_settings.call(next);
                                    on_scan_now.call(());
                                },
                            }
                        }

                        div { class: "setting-row", style: "flex-direction: column; align-items: stretch;",
                            div { style: "display: flex; justify-content: space-between; align-items: center; gap: 12px;",
                                div { class: "setting-label",
                                    strong { "Pastas personalizadas de jogos" }
                                    span {
                                        "Além de Steam, XboxGames, Epic, GOG, Ubisoft, Rockstar e pastas padrão (Jogos / Games), adicione diretórios extras para escanear."
                                    }
                                }
                                button {
                                    r#type: "button",
                                    class: "glass-btn",
                                    onclick: move |_| {
                                        let s_for_browse_dir = s_for_browse_dir.clone();
                                        spawn(async move {
                                            let picked = tokio::task::spawn_blocking(|| {
                                                rfd::FileDialog::new()
                                                    .set_title("Selecionar pasta de jogos")
                                                    .pick_folder()
                                            })
                                            .await
                                            .ok()
                                            .flatten();
                                            if let Some(dir) = picked {
                                                let path_str = dir.to_string_lossy().to_string();
                                                let mut next = s_for_browse_dir;
                                                if !next
                                                    .custom_scan_dirs
                                                    .iter()
                                                    .any(|d| d.eq_ignore_ascii_case(&path_str))
                                                {
                                                    next.custom_scan_dirs.push(path_str);
                                                    on_update_settings.call(next);
                                                }
                                            }
                                        });
                                    },
                                    Icon { name: "folder-plus", size: 15 }
                                    span { "Escolher Pasta" }
                                }
                            }

                            div { class: "form-input-row", style: "margin-top: 8px;",
                                input {
                                    r#type: "text",
                                    class: "text-input",
                                    placeholder: "Ex.: H:\\GTAVEnhanced ou D:\\MeusJogos",
                                    value: "{manual_dir}",
                                    oninput: move |e| manual_dir.set(e.value()),
                                    onkeydown: move |e| {
                                        if e.key() == Key::Enter {
                                            let trimmed = manual_dir.read().trim().to_string();
                                            if !trimmed.is_empty() {
                                                let mut next = s_for_add_dir_key.clone();
                                                if !next.custom_scan_dirs.iter().any(|d| d.eq_ignore_ascii_case(&trimmed)) {
                                                    next.custom_scan_dirs.push(trimmed);
                                                    on_update_settings.call(next);
                                                }
                                                manual_dir.set(String::new());
                                            }
                                        }
                                    },
                                }
                                button {
                                    r#type: "button",
                                    class: "glass-btn",
                                    disabled: manual_dir.read().trim().is_empty(),
                                    onclick: move |_| {
                                        let trimmed = manual_dir.read().trim().to_string();
                                        if !trimmed.is_empty() {
                                            let mut next = s_for_add_dir.clone();
                                            if !next.custom_scan_dirs.iter().any(|d| d.eq_ignore_ascii_case(&trimmed)) {
                                                next.custom_scan_dirs.push(trimmed);
                                                on_update_settings.call(next);
                                            }
                                            manual_dir.set(String::new());
                                        }
                                    },
                                    "Adicionar"
                                }
                            }

                            if !settings.custom_scan_dirs.is_empty() {
                                div { class: "folder-list", style: "margin-top: 10px;",
                                    for dir in &settings.custom_scan_dirs {
                                        {
                                            let d_rem = dir.clone();
                                            let s_rem = settings.clone();
                                            rsx! {
                                                div { key: "{dir}", class: "folder-item",
                                                    span { style: "word-break: break-all;", "{dir}" }
                                                    button {
                                                        r#type: "button",
                                                        class: "icon-btn-subtle",
                                                        title: "Remover pasta",
                                                        "aria-label": "Remover {dir}",
                                                        onclick: move |_| {
                                                            let mut next = s_rem.clone();
                                                            next.custom_scan_dirs.retain(|x| x != &d_rem);
                                                            on_update_settings.call(next);
                                                        },
                                                        Icon { name: "trash", size: 14 }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        div { class: "setting-row",
                            div { class: "setting-label",
                                strong { "Executar varredura completa agora" }
                                span {
                                    if let Some(ref ts) = last_scan_at {
                                        "Última varredura: {format_local_datetime(ts)}"
                                    } else {
                                        "Nenhuma varredura concluída ainda."
                                    }
                                }
                            }
                            button {
                                r#type: "button",
                                class: "primary-btn primary-btn-sm",
                                disabled: scanning,
                                onclick: move |_| on_scan_now.call(()),
                                Icon {
                                    name: "refresh",
                                    size: 14,
                                    class: if scanning { "spin".to_string() } else { String::new() },
                                }
                                span { if scanning { "Escaneando..." } else { "Escanear Agora" } }
                            }
                        }
                            }
                        }
                    }

                    if cur_sec == SettingsSection::Monitor {
                        {
                            let s_for_poll = settings.clone();
                            rsx! {
                        h2 { class: "settings-section-title", "Contador de Horas em Segundo Plano" }

                        div { class: "setting-row",
                            div { class: "setting-label",
                                strong { "Status do monitor de processos" }
                                span {
                                    "Ativo continuamente em thread Rust nativa. Detecta e contabiliza horas mesmo quando você abre o jogo diretamente pelo Steam, Área de Trabalho ou Explorer."
                                }
                            }
                            span {
                                class: "source-chip",
                                style: "background: var(--live-bg); color: var(--live-text); border: 1px solid var(--live-border); padding: 5px 11px;",
                                "Monitorando {games_count} "
                                if games_count == 1 { "jogo" } else { "jogos" }
                            }
                        }

                        div { class: "setting-row",
                            div { class: "setting-label",
                                strong { "Intervalo de verificação de processos" }
                                span {
                                    "Define a cada quantos segundos o Nexus verifica os processos ativos do Windows."
                                }
                            }
                            select {
                                class: "glass-select",
                                value: "{settings.process_poll_interval_secs}",
                                "aria-label": "Intervalo de verificação",
                                onchange: move |e| {
                                    if let Ok(secs) = e.value().parse::<u64>() {
                                        let mut next = s_for_poll.clone();
                                        next.process_poll_interval_secs = secs;
                                        on_update_settings.call(next);
                                    }
                                },
                                option { value: "1", "1 segundo (Instantâneo)" }
                                option { value: "2", "2 segundos (Recomendado)" }
                                option { value: "3", "3 segundos" }
                                option { value: "5", "5 segundos" }
                                option { value: "10", "10 segundos (Econômico)" }
                            }
                        }

                        div { class: "setting-row",
                            div { class: "setting-label",
                                strong { "Sessões ativas agora" }
                                span {
                                    if has_running_games {
                                        "{running_summary}"
                                    } else {
                                        "Nenhum jogo monitorado está em execução neste instante."
                                    }
                                }
                            }
                        }
                            }
                        }
                    }

                    if cur_sec == SettingsSection::About {
                        h2 { class: "settings-section-title", "Sobre o Nexus Game Hub" }

                        div { class: "meta-grid",
                            div { class: "meta-box",
                                span { "Versão" }
                                strong {
                                    if cfg!(feature = "debug-updater") {
                                        "{crate::updater::CURRENT_VERSION} Debug (Windows x64)"
                                    } else {
                                        "{crate::updater::CURRENT_VERSION} (Windows x64)"
                                    }
                                }
                            }
                            div { class: "meta-box",
                                span { "Motor Nativo" }
                                strong { "100% Rust (Dioxus Desktop)" }
                            }
                            div { class: "meta-box",
                                span { "Atualizações GitHub" }
                                strong {
                                    if let Some(ref ts) = settings.last_update_check_at {
                                        "Checado: {format_local_datetime(ts)}"
                                    } else {
                                        "Automático a cada 24h"
                                    }
                                }
                            }
                            div { class: "meta-box",
                                span { "Jogos Monitorados" }
                                strong { "{games_count} reais locais" }
                            }
                        }

                        div { class: "setting-row",
                            div { class: "setting-label",
                                strong { "Atualizações do Nexus Launcher" }
                                span {
                                    "Verifica novas versões em github.com/nexora-sudo/Nexus-Launcher automaticamente a cada 24 horas ou sob demanda."
                                }
                            }
                            div { style: "display: flex; gap: 8px; flex-wrap: wrap;",
                                button {
                                    r#type: "button",
                                    class: "primary-btn primary-btn-sm",
                                    disabled: checking_updates,
                                    onclick: move |_| on_check_updates.call(()),
                                    Icon {
                                        name: "refresh",
                                        size: 14,
                                        class: if checking_updates { "spin".to_string() } else { String::new() },
                                    }
                                    span {
                                        if checking_updates { "Verificando..." } else { "Verificar Atualizações" }
                                    }
                                }
                                if cfg!(feature = "debug-updater") {
                                    button {
                                        r#type: "button",
                                        class: "glass-btn debug-sim-btn",
                                        onclick: move |_| {
                                            if let Some(ref handler) = on_simulate_update {
                                                handler.call(());
                                            }
                                        },
                                        Icon { name: "flask", size: 14 }
                                        span { "Simular Atualização" }
                                    }
                                }
                            }
                        }

                        div { class: "form-field",
                            label { "Banco de dados local (persistência atômica JSON)" }
                            div { class: "code-path",
                                if data_path.is_empty() {
                                    "%APPDATA%\\NexusGameHub\\library.json"
                                } else {
                                    "{data_path}"
                                }
                            }
                        }

                        div {
                            button {
                                r#type: "button",
                                class: "glass-btn",
                                onclick: move |_| on_open_data_folder.call(()),
                                Icon { name: "folder-open", size: 15 }
                                span { "Abrir pasta de dados" }
                            }
                        }
                    }
                }
            }
        }
    }
}
