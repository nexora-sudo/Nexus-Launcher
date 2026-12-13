use crate::models::InterfaceSettings;

#[derive(Debug, Clone, Copy)]
pub struct AccentSwatch {
    pub id: &'static str,
    pub name: &'static str,
    pub hex: &'static str,
}

/// Curated Nexus accent palette — blue-first, strictly zero purple defaults.
pub const ACCENT_SWATCHES: &[AccentSwatch] = &[
    AccentSwatch { id: "sapphire", name: "Safira Nexus", hex: "#1261d1" },
    AccentSwatch { id: "cerulean", name: "Azul Cerúleo", hex: "#0273b8" },
    AccentSwatch { id: "ocean-cyan", name: "Ciano Oceano", hex: "#0891b2" },
    AccentSwatch { id: "cobalt", name: "Azul Cobalto", hex: "#1d4ed8" },
    AccentSwatch { id: "arctic-teal", name: "Azul Petróleo", hex: "#0f766e" },
    AccentSwatch { id: "emerald", name: "Esmeralda", hex: "#059669" },
    AccentSwatch { id: "amber", name: "Âmbar Solar", hex: "#b45309" },
    AccentSwatch { id: "crimson", name: "Rubi Escuro", hex: "#be123c" },
];

#[derive(Debug, Clone, Copy)]
pub struct SurfacePresetMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub dark_canvas: [u8; 3],
    pub dark_surface: [u8; 3],
    pub light_canvas: [u8; 3],
    pub light_surface: [u8; 3],
    pub ambient_dark: [&'static str; 3],
    pub ambient_light: [&'static str; 3],
}

pub const SURFACE_PRESETS: &[SurfacePresetMeta] = &[
    SurfacePresetMeta {
        id: "ocean",
        name: "Azul Oceano",
        description: "Safira profundo e vidro glaciar clássico do Nexus",
        dark_canvas: [5, 14, 28],
        dark_surface: [13, 34, 62],
        light_canvas: [206, 229, 250],
        light_surface: [255, 255, 255],
        ambient_dark: [
            "rgba(14, 165, 233, 0.42)",
            "rgba(24, 118, 242, 0.34)",
            "rgba(6, 182, 212, 0.26)",
        ],
        ambient_light: [
            "rgba(56, 189, 248, 0.52)",
            "rgba(14, 165, 233, 0.40)",
            "rgba(11, 102, 220, 0.26)",
        ],
    },
    SurfacePresetMeta {
        id: "glacier",
        name: "Ciano Glacial",
        description: "Reflexos árticos ciano-azul com brilho cristalino",
        dark_canvas: [4, 20, 32],
        dark_surface: [10, 44, 64],
        light_canvas: [202, 238, 248],
        light_surface: [248, 254, 255],
        ambient_dark: [
            "rgba(6, 182, 212, 0.44)",
            "rgba(14, 165, 233, 0.34)",
            "rgba(20, 184, 166, 0.24)",
        ],
        ambient_light: [
            "rgba(34, 211, 238, 0.48)",
            "rgba(56, 189, 248, 0.38)",
            "rgba(14, 165, 233, 0.24)",
        ],
    },
    SurfacePresetMeta {
        id: "deep_cobalt",
        name: "Cobalto Profundo",
        description: "Azul marítimo denso com contraste elevado",
        dark_canvas: [4, 10, 24],
        dark_surface: [12, 28, 58],
        light_canvas: [212, 227, 248],
        light_surface: [252, 254, 255],
        ambient_dark: [
            "rgba(29, 78, 216, 0.42)",
            "rgba(2, 132, 199, 0.32)",
            "rgba(14, 116, 144, 0.24)",
        ],
        ambient_light: [
            "rgba(59, 130, 246, 0.42)",
            "rgba(14, 165, 233, 0.34)",
            "rgba(37, 99, 235, 0.22)",
        ],
    },
    SurfacePresetMeta {
        id: "slate",
        name: "Ardósia Fria",
        description: "Vidro neutro azulado minimalista e discreto",
        dark_canvas: [11, 17, 26],
        dark_surface: [24, 36, 52],
        light_canvas: [223, 232, 242],
        light_surface: [255, 255, 255],
        ambient_dark: [
            "rgba(56, 189, 248, 0.24)",
            "rgba(59, 130, 246, 0.20)",
            "rgba(14, 165, 233, 0.16)",
        ],
        ambient_light: [
            "rgba(125, 211, 252, 0.36)",
            "rgba(96, 165, 250, 0.26)",
            "rgba(56, 189, 248, 0.18)",
        ],
    },
];

pub fn cover_aspect_to_css(aspect: &str) -> &'static str {
    match aspect {
        "3:4" => "3 / 4",
        "16:9" => "16 / 9",
        "1:1" => "1 / 1",
        _ => "2 / 3",
    }
}

/// Native Win32 Registry check for Windows light/dark app theme (`AppsUseLightTheme`).
pub fn read_windows_system_theme() -> &'static str {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
            REG_DWORD,
        };

        let subkey: Vec<u16> =
            OsStr::new("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
        let val_name: Vec<u16> = OsStr::new("AppsUseLightTheme")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            let mut hkey: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) == 0 {
                let mut dtype: u32 = 0;
                let mut value: u32 = 0;
                let mut size: u32 = std::mem::size_of::<u32>() as u32;
                let res = RegQueryValueExW(
                    hkey,
                    val_name.as_ptr(),
                    std::ptr::null_mut(),
                    &mut dtype,
                    &mut value as *mut u32 as *mut u8,
                    &mut size,
                );
                RegCloseKey(hkey);
                if res == 0 && dtype == REG_DWORD {
                    return if value == 1 { "light" } else { "dark" };
                }
            }
        }
    }
    "dark"
}

pub fn resolve_effective_theme(mode: &str) -> &'static str {
    match mode {
        "dark" => "dark",
        "light" => "light",
        _ => read_windows_system_theme(),
    }
}

fn hex_to_rgb(hex: &str) -> [u8; 3] {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() != 6 || !clean.bytes().all(|b| b.is_ascii_hexdigit()) {
        return [18, 97, 209];
    }
    let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(18);
    let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(97);
    let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(209);
    [r, g, b]
}

fn rgb_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

fn mix_rgb(a: [u8; 3], b: [u8; 3], t: f64) -> [u8; 3] {
    let lerp = |x: u8, y: u8| -> u8 {
        ((x as f64) + ((y as f64) - (x as f64)) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    [lerp(a[0], b[0]), lerp(a[1], b[1]), lerp(a[2], b[2])]
}

fn relative_luminance(rgb: [u8; 3]) -> f64 {
    let lin = |c: u8| -> f64 {
        let s = c as f64 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

fn contrast_ratio(fg: [u8; 3], bg: [u8; 3]) -> f64 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let hi = l1.max(l2);
    let lo = l1.min(l2);
    (hi + 0.05) / (lo + 0.05)
}

/// Generate pure-Rust dynamic CSS custom properties applied instantaneously to the UI.
pub fn build_dynamic_theme_css(raw: &InterfaceSettings, effective_theme: &str) -> String {
    let mut cfg = raw.clone();
    cfg.sanitize();
    let is_dark = effective_theme != "light";

    // 1. Accent color derivatives with automatic WCAG contrast for text-on-accent
    let accent_rgb = hex_to_rgb(&cfg.accent_color);
    let accent_hover_rgb = if is_dark {
        mix_rgb(accent_rgb, [255, 255, 255], 0.12)
    } else {
        mix_rgb(accent_rgb, [0, 0, 0], 0.12)
    };
    let accent_sec_rgb = if is_dark {
        mix_rgb(accent_rgb, [2, 115, 184], 0.42)
    } else {
        mix_rgb(accent_rgb, [2, 106, 167], 0.42)
    };
    let accent_sec_hover_rgb = if is_dark {
        mix_rgb(accent_sec_rgb, [255, 255, 255], 0.10)
    } else {
        mix_rgb(accent_sec_rgb, [0, 0, 0], 0.12)
    };
    let accent_light_tint = mix_rgb(accent_rgb, [186, 230, 253], 0.45);

    let white_contrast = contrast_ratio([255, 255, 255], accent_rgb);
    let on_primary = if white_contrast >= 3.3 {
        "#ffffff"
    } else {
        "#071629"
    };

    let accent_hex = rgb_to_hex(accent_rgb);
    let accent_hover_hex = rgb_to_hex(accent_hover_rgb);
    let accent_sec_hex = rgb_to_hex(accent_sec_rgb);
    let accent_sec_hover_hex = rgb_to_hex(accent_sec_hover_rgb);
    let accent_cyan_hex = if is_dark {
        rgb_to_hex(accent_light_tint)
    } else {
        accent_hex.clone()
    };

    let opacity = cfg.glass_opacity.clamp(0.25, 0.90);
    let hover_opacity = (opacity + 0.16).min(0.94);
    let strong_opacity = (opacity + 0.24).min(0.95);
    let sidebar_opacity = (opacity + 0.10).min(0.92);
    let shell_opacity = (opacity - 0.08).max(0.24);

    let (bg_canvas, bg_shell, bg_sidebar, bg_surface, bg_surface_hover, bg_surface_strong, amb_top, amb_right, amb_bottom) =
        if cfg.surface_preset == "custom" {
            let custom_rgb = hex_to_rgb(&cfg.custom_surface_color);
            let dark_canvas = mix_rgb(custom_rgb, [3, 10, 20], 0.55);
            let dark_surf = mix_rgb(custom_rgb, [14, 34, 62], 0.35);
            let light_canvas = mix_rgb(custom_rgb, [224, 239, 252], 0.78);
            let light_surf = mix_rgb(custom_rgb, [255, 255, 255], 0.86);

            if is_dark {
                (
                    format!("rgba({}, {}, {}, 0.96)", dark_canvas[0], dark_canvas[1], dark_canvas[2]),
                    format!("rgba({}, {}, {}, {:.2})", dark_canvas[0], dark_canvas[1], dark_canvas[2], shell_opacity),
                    format!("rgba({}, {}, {}, {:.2})", dark_canvas[0], dark_canvas[1], dark_canvas[2], sidebar_opacity),
                    format!("rgba({}, {}, {}, {:.2})", dark_surf[0], dark_surf[1], dark_surf[2], opacity),
                    format!(
                        "rgba({}, {}, {}, {:.2})",
                        dark_surf[0].saturating_add(12),
                        dark_surf[1].saturating_add(18),
                        dark_surf[2].saturating_add(24),
                        hover_opacity
                    ),
                    format!("rgba({}, {}, {}, {:.2})", dark_surf[0], dark_surf[1], dark_surf[2], strong_opacity),
                    format!(
                        "radial-gradient(ellipse 68% 52% at 18% -4%, rgba({}, {}, {}, 0.42), transparent 68%)",
                        accent_rgb[0], accent_rgb[1], accent_rgb[2]
                    ),
                    format!(
                        "radial-gradient(ellipse 58% 56% at 88% 12%, rgba({}, {}, {}, 0.42), transparent 70%)",
                        custom_rgb[0], custom_rgb[1], custom_rgb[2]
                    ),
                    format!(
                        "radial-gradient(ellipse 66% 52% at 54% 104%, rgba({}, {}, {}, 0.28), transparent 68%)",
                        accent_sec_rgb[0], accent_sec_rgb[1], accent_sec_rgb[2]
                    ),
                )
            } else {
                (
                    format!("rgba({}, {}, {}, 0.97)", light_canvas[0], light_canvas[1], light_canvas[2]),
                    format!("rgba({}, {}, {}, {:.2})", light_surf[0], light_surf[1], light_surf[2], shell_opacity),
                    format!("rgba({}, {}, {}, {:.2})", light_canvas[0], light_canvas[1], light_canvas[2], sidebar_opacity),
                    format!("rgba({}, {}, {}, {:.2})", light_surf[0], light_surf[1], light_surf[2], opacity),
                    format!("rgba(255, 255, 255, {:.2})", hover_opacity),
                    format!("rgba(255, 255, 255, {:.2})", strong_opacity),
                    format!(
                        "radial-gradient(ellipse 68% 54% at 16% -4%, rgba({}, {}, {}, 0.34), transparent 66%)",
                        accent_rgb[0], accent_rgb[1], accent_rgb[2]
                    ),
                    format!(
                        "radial-gradient(ellipse 60% 56% at 88% 10%, rgba({}, {}, {}, 0.28), transparent 68%)",
                        custom_rgb[0], custom_rgb[1], custom_rgb[2]
                    ),
                    format!(
                        "radial-gradient(ellipse 68% 52% at 50% 106%, rgba({}, {}, {}, 0.22), transparent 68%)",
                        accent_sec_rgb[0], accent_sec_rgb[1], accent_sec_rgb[2]
                    ),
                )
            }
        } else {
            let preset = SURFACE_PRESETS
                .iter()
                .find(|p| p.id == cfg.surface_preset)
                .unwrap_or(&SURFACE_PRESETS[0]);
            let canvas = if is_dark { preset.dark_canvas } else { preset.light_canvas };
            let surf = if is_dark { preset.dark_surface } else { preset.light_surface };
            let amb = if is_dark { preset.ambient_dark } else { preset.ambient_light };

            (
                format!(
                    "rgba({}, {}, {}, {})",
                    canvas[0],
                    canvas[1],
                    canvas[2],
                    if is_dark { "0.96" } else { "0.97" }
                ),
                format!(
                    "rgba({}, {}, {}, {:.2})",
                    if is_dark { canvas[0] } else { 236 },
                    if is_dark { canvas[1] } else { 246 },
                    if is_dark { canvas[2] } else { 255 },
                    shell_opacity
                ),
                format!(
                    "rgba({}, {}, {}, {:.2})",
                    if is_dark { canvas[0] } else { canvas[0].saturating_add(18) },
                    if is_dark { canvas[1] } else { canvas[1].saturating_add(12) },
                    if is_dark { canvas[2] } else { canvas[2].saturating_add(5) },
                    sidebar_opacity
                ),
                format!("rgba({}, {}, {}, {:.2})", surf[0], surf[1], surf[2], opacity),
                if is_dark {
                    format!(
                        "rgba({}, {}, {}, {:.2})",
                        surf[0].saturating_add(12),
                        surf[1].saturating_add(22),
                        surf[2].saturating_add(34),
                        hover_opacity
                    )
                } else {
                    format!("rgba(255, 255, 255, {:.2})", hover_opacity)
                },
                format!("rgba({}, {}, {}, {:.2})", surf[0], surf[1], surf[2], strong_opacity),
                format!("radial-gradient(ellipse 68% 52% at 18% -4%, {}, transparent 68%)", amb[0]),
                format!("radial-gradient(ellipse 58% 56% at 88% 12%, {}, transparent 70%)", amb[1]),
                format!("radial-gradient(ellipse 66% 52% at 54% 104%, {}, transparent 68%)", amb[2]),
            )
        };

    let blur_px = cfg.glass_blur_px.clamp(6, 32);
    let blur_soft_px = ((blur_px as f64) * 0.75).round().max(4.0) as u32;
    let radius_card = cfg.border_radius_px.clamp(4, 24);
    let radius_panel = (radius_card + 2).min(28);
    let radius_control = ((radius_card as f64) * 0.72).round().max(4.0) as u32;
    let font_px = (cfg.font_scale_pct.clamp(85, 120) as f64 / 100.0) * 16.0;
    let card_size = cfg.card_size_px.clamp(145, 240);
    let cover_ratio = cover_aspect_to_css(&cfg.cover_aspect);

    format!(
        r#"html {{ font-size: {font_px:.2}px; }}
.nexus-root[data-theme="{effective_theme}"] {{
  --accent-primary: {accent_hex};
  --accent-primary-hover: {accent_hover_hex};
  --accent-secondary: {accent_sec_hex};
  --accent-cyan: {accent_cyan_hex};
  --accent-soft: rgba({ar}, {ag}, {ab}, {soft_a});
  --accent-soft-border: rgba({ar}, {ag}, {ab}, {soft_b});
  --accent-gradient: linear-gradient(135deg, {accent_hex} 0%, {accent_sec_hex} 100%);
  --accent-gradient-hover: linear-gradient(135deg, {accent_hover_hex} 0%, {accent_sec_hover_hex} 100%);
  --accent-on-primary: {on_primary};
  --disk-bar: linear-gradient(90deg, {accent_hex} 0%, {accent_cyan_hex} 100%);
  --bg-canvas: {bg_canvas};
  --bg-shell: {bg_shell};
  --bg-sidebar: {bg_sidebar};
  --bg-surface: {bg_surface};
  --bg-surface-hover: {bg_surface_hover};
  --bg-surface-strong: {bg_surface_strong};
  --ambient-top: {amb_top};
  --ambient-right: {amb_right};
  --ambient-bottom: {amb_bottom};
  --glass-blur: {blur_px}px;
  --glass-blur-soft: {blur_soft_px}px;
  --radius-card: {radius_card}px;
  --radius-panel: {radius_panel}px;
  --radius-control: {radius_control}px;
  --library-card-min: {card_size}px;
  --cover-aspect-ratio: {cover_ratio};
}}"#,
        ar = accent_rgb[0],
        ag = accent_rgb[1],
        ab = accent_rgb[2],
        soft_a = if is_dark { "0.24" } else { "0.14" },
        soft_b = if is_dark { "0.48" } else { "0.38" },
    )
}
