import type { CoverAspect, InterfaceSettings, SurfacePreset, ThemeMode } from "./types";

export const DEFAULT_INTERFACE_SETTINGS: InterfaceSettings = {
  theme_mode: "dark",
  accent_color: "#1261d1",
  surface_preset: "ocean",
  custom_surface_color: "#0a2548",
  glass_opacity: 0.52,
  glass_blur_px: 18,
  border_radius_px: 14,
  font_scale_pct: 100,
  card_size_px: 178,
  cover_aspect: "2:3",
};

export interface AccentSwatch {
  id: string;
  name: string;
  hex: string;
}

/** Curated Nexus accent palette — blue-first, zero purple defaults. */
export const ACCENT_SWATCHES: AccentSwatch[] = [
  { id: "sapphire", name: "Safira Nexus", hex: "#1261d1" },
  { id: "cerulean", name: "Azul Cerúleo", hex: "#0273b8" },
  { id: "ocean-cyan", name: "Ciano Oceano", hex: "#0891b2" },
  { id: "cobalt", name: "Azul Cobalto", hex: "#1d4ed8" },
  { id: "arctic-teal", name: "Azul Petróleo", hex: "#0f766e" },
  { id: "emerald", name: "Esmeralda", hex: "#059669" },
  { id: "amber", name: "Âmbar Solar", hex: "#b45309" },
  { id: "crimson", name: "Rubi Escuro", hex: "#be123c" },
];

export interface SurfacePresetMeta {
  id: SurfacePreset;
  name: string;
  description: string;
  darkCanvas: [number, number, number];
  darkSurface: [number, number, number];
  lightCanvas: [number, number, number];
  lightSurface: [number, number, number];
  ambientDark: [string, string, string];
  ambientLight: [string, string, string];
}

export const SURFACE_PRESETS: SurfacePresetMeta[] = [
  {
    id: "ocean",
    name: "Azul Oceano",
    description: "Safira profundo e vidro glaciar clássico do Nexus",
    darkCanvas: [5, 14, 28],
    darkSurface: [13, 34, 62],
    lightCanvas: [206, 229, 250],
    lightSurface: [255, 255, 255],
    ambientDark: [
      "rgba(14, 165, 233, 0.42)",
      "rgba(24, 118, 242, 0.34)",
      "rgba(6, 182, 212, 0.26)",
    ],
    ambientLight: [
      "rgba(56, 189, 248, 0.52)",
      "rgba(14, 165, 233, 0.40)",
      "rgba(11, 102, 220, 0.26)",
    ],
  },
  {
    id: "glacier",
    name: "Ciano Glacial",
    description: "Reflexos árticos ciano-azul com brilho cristalino",
    darkCanvas: [4, 20, 32],
    darkSurface: [10, 44, 64],
    lightCanvas: [202, 238, 248],
    lightSurface: [248, 254, 255],
    ambientDark: [
      "rgba(6, 182, 212, 0.44)",
      "rgba(14, 165, 233, 0.34)",
      "rgba(20, 184, 166, 0.24)",
    ],
    ambientLight: [
      "rgba(34, 211, 238, 0.48)",
      "rgba(56, 189, 248, 0.38)",
      "rgba(14, 165, 233, 0.24)",
    ],
  },
  {
    id: "deep_cobalt",
    name: "Cobalto Profundo",
    description: "Azul marítimo denso com contraste elevado",
    darkCanvas: [4, 10, 24],
    darkSurface: [12, 28, 58],
    lightCanvas: [212, 227, 248],
    lightSurface: [252, 254, 255],
    ambientDark: [
      "rgba(29, 78, 216, 0.42)",
      "rgba(2, 132, 199, 0.32)",
      "rgba(14, 116, 144, 0.24)",
    ],
    ambientLight: [
      "rgba(59, 130, 246, 0.42)",
      "rgba(14, 165, 233, 0.34)",
      "rgba(37, 99, 235, 0.22)",
    ],
  },
  {
    id: "slate",
    name: "Ardósia Fria",
    description: "Vidro neutro azulado minimalista e discreto",
    darkCanvas: [11, 17, 26],
    darkSurface: [24, 36, 52],
    lightCanvas: [223, 232, 242],
    lightSurface: [255, 255, 255],
    ambientDark: [
      "rgba(56, 189, 248, 0.24)",
      "rgba(59, 130, 246, 0.20)",
      "rgba(14, 165, 233, 0.16)",
    ],
    ambientLight: [
      "rgba(125, 211, 252, 0.36)",
      "rgba(96, 165, 250, 0.26)",
      "rgba(56, 189, 248, 0.18)",
    ],
  },
];

function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace("#", "").trim();
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) {
    return [18, 97, 209];
  }
  return [
    parseInt(clean.slice(0, 2), 16),
    parseInt(clean.slice(2, 4), 16),
    parseInt(clean.slice(4, 6), 16),
  ];
}

function rgbToHex(r: number, g: number, b: number): string {
  const clamp = (v: number) => Math.max(0, Math.min(255, Math.round(v)));
  return (
    "#" +
    [clamp(r), clamp(g), clamp(b)]
      .map((v) => v.toString(16).padStart(2, "0"))
      .join("")
  );
}

function mixRgb(
  a: [number, number, number],
  b: [number, number, number],
  t: number
): [number, number, number] {
  return [
    Math.round(a[0] + (b[0] - a[0]) * t),
    Math.round(a[1] + (b[1] - a[1]) * t),
    Math.round(a[2] + (b[2] - a[2]) * t),
  ];
}

function relativeLuminance([r, g, b]: [number, number, number]): number {
  const lin = [r, g, b].map((c) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
}

function contrastRatio(
  fg: [number, number, number],
  bg: [number, number, number]
): number {
  const l1 = relativeLuminance(fg);
  const l2 = relativeLuminance(bg);
  const hi = Math.max(l1, l2);
  const lo = Math.min(l1, l2);
  return (hi + 0.05) / (lo + 0.05);
}

export function resolveEffectiveTheme(mode: ThemeMode): "dark" | "light" {
  if (mode === "dark" || mode === "light") return mode;
  if (typeof window !== "undefined" && window.matchMedia) {
    return window.matchMedia("(prefers-color-scheme: light)").matches
      ? "light"
      : "dark";
  }
  return "dark";
}

export function coverAspectToCss(aspect: CoverAspect): string {
  switch (aspect) {
    case "2:3":
      return "2 / 3";
    case "3:4":
      return "3 / 4";
    case "16:9":
      return "16 / 9";
    case "1:1":
      return "1 / 1";
  }
}

/**
 * Apply the complete Nexus Liquid Glass customization instantaneously across the entire app
 * via CSS custom properties on :root.
 */
export function applyInterfaceCustomization(
  raw: InterfaceSettings | undefined
): "dark" | "light" {
  const cfg: InterfaceSettings = {
    ...DEFAULT_INTERFACE_SETTINGS,
    ...(raw ?? {}),
  };

  const effectiveTheme = resolveEffectiveTheme(cfg.theme_mode);
  const root = document.documentElement;
  root.setAttribute("data-theme", effectiveTheme);

  // 1. Accent color derivatives with automatic WCAG legibility for text-on-accent
  const accentRgb = hexToRgb(cfg.accent_color);
  const accentHoverRgb =
    effectiveTheme === "dark"
      ? mixRgb(accentRgb, [255, 255, 255], 0.12)
      : mixRgb(accentRgb, [0, 0, 0], 0.12);
  // Shift secondary stop slightly deeper/cooler for Liquid Glass depth
  const accentSecondaryRgb =
    effectiveTheme === "dark"
      ? mixRgb(accentRgb, [2, 115, 184], 0.42)
      : mixRgb(accentRgb, [2, 106, 167], 0.42);
  const accentSecondaryHoverRgb =
    effectiveTheme === "dark"
      ? mixRgb(accentSecondaryRgb, [255, 255, 255], 0.1)
      : mixRgb(accentSecondaryRgb, [0, 0, 0], 0.12);
  const accentLightTint = mixRgb(accentRgb, [186, 230, 253], 0.45);

  const whiteContrast = contrastRatio([255, 255, 255], accentRgb);
  const onPrimary = whiteContrast >= 3.8 ? "#ffffff" : "#071629";

  const accentHex = rgbToHex(...accentRgb);
  const accentHoverHex = rgbToHex(...accentHoverRgb);
  const accentSecHex = rgbToHex(...accentSecondaryRgb);
  const accentSecHoverHex = rgbToHex(...accentSecondaryHoverRgb);
  const accentCyanHex =
    effectiveTheme === "dark" ? rgbToHex(...accentLightTint) : accentHex;

  root.style.setProperty("--accent-primary", accentHex);
  root.style.setProperty("--accent-primary-hover", accentHoverHex);
  root.style.setProperty("--accent-secondary", accentSecHex);
  root.style.setProperty("--accent-cyan", accentCyanHex);
  root.style.setProperty(
    "--accent-soft",
    `rgba(${accentRgb[0]}, ${accentRgb[1]}, ${accentRgb[2]}, ${
      effectiveTheme === "dark" ? 0.24 : 0.14
    })`
  );
  root.style.setProperty(
    "--accent-soft-border",
    `rgba(${accentRgb[0]}, ${accentRgb[1]}, ${accentRgb[2]}, ${
      effectiveTheme === "dark" ? 0.48 : 0.38
    })`
  );
  root.style.setProperty(
    "--accent-gradient",
    `linear-gradient(135deg, ${accentHex} 0%, ${accentSecHex} 100%)`
  );
  root.style.setProperty(
    "--accent-gradient-hover",
    `linear-gradient(135deg, ${accentHoverHex} 0%, ${accentSecHoverHex} 100%)`
  );
  root.style.setProperty("--accent-on-primary", onPrimary);
  root.style.setProperty(
    "--disk-bar",
    `linear-gradient(90deg, ${accentHex} 0%, ${accentCyanHex} 100%)`
  );

  // 2. Surface & ambient colors driven by preset or custom tint + user glass opacity
  const opacity = Math.max(0.25, Math.min(0.9, cfg.glass_opacity));
  const hoverOpacity = Math.min(0.94, opacity + 0.16);
  const strongOpacity = Math.min(0.95, opacity + 0.24);
  const sidebarOpacity = Math.min(0.92, opacity + 0.1);
  const shellOpacity = Math.max(0.24, opacity - 0.08);

  if (cfg.surface_preset === "custom") {
    const customRgb = hexToRgb(cfg.custom_surface_color);
    const darkCanvas = mixRgb(customRgb, [3, 10, 20], 0.55);
    const darkSurf = mixRgb(customRgb, [14, 34, 62], 0.35);
    const lightCanvas = mixRgb(customRgb, [224, 239, 252], 0.78);
    const lightSurf = mixRgb(customRgb, [255, 255, 255], 0.86);

    if (effectiveTheme === "dark") {
      root.style.setProperty(
        "--bg-canvas",
        `rgba(${darkCanvas[0]}, ${darkCanvas[1]}, ${darkCanvas[2]}, 0.96)`
      );
      root.style.setProperty(
        "--bg-shell",
        `rgba(${darkCanvas[0]}, ${darkCanvas[1]}, ${darkCanvas[2]}, ${shellOpacity.toFixed(2)})`
      );
      root.style.setProperty(
        "--bg-sidebar",
        `rgba(${darkCanvas[0]}, ${darkCanvas[1]}, ${darkCanvas[2]}, ${sidebarOpacity.toFixed(2)})`
      );
      root.style.setProperty(
        "--bg-surface",
        `rgba(${darkSurf[0]}, ${darkSurf[1]}, ${darkSurf[2]}, ${opacity.toFixed(2)})`
      );
      root.style.setProperty(
        "--bg-surface-hover",
        `rgba(${Math.min(255, darkSurf[0] + 12)}, ${Math.min(255, darkSurf[1] + 18)}, ${Math.min(255, darkSurf[2] + 24)}, ${hoverOpacity.toFixed(2)})`
      );
      root.style.setProperty(
        "--bg-surface-strong",
        `rgba(${darkSurf[0]}, ${darkSurf[1]}, ${darkSurf[2]}, ${strongOpacity.toFixed(2)})`
      );
      root.style.setProperty(
        "--ambient-top",
        `radial-gradient(ellipse 68% 52% at 18% -4%, rgba(${accentRgb[0]}, ${accentRgb[1]}, ${accentRgb[2]}, 0.42), transparent 68%)`
      );
      root.style.setProperty(
        "--ambient-right",
        `radial-gradient(ellipse 58% 56% at 88% 12%, rgba(${customRgb[0]}, ${customRgb[1]}, ${customRgb[2]}, 0.42), transparent 70%)`
      );
      root.style.setProperty(
        "--ambient-bottom",
        `radial-gradient(ellipse 66% 52% at 54% 104%, rgba(${accentSecRgbFallback(accentSecondaryRgb)}, 0.28), transparent 68%)`
      );
    } else {
      root.style.setProperty(
        "--bg-canvas",
        `rgba(${lightCanvas[0]}, ${lightCanvas[1]}, ${lightCanvas[2]}, 0.97)`
      );
      root.style.setProperty(
        "--bg-shell",
        `rgba(${lightSurf[0]}, ${lightSurf[1]}, ${lightSurf[2]}, ${shellOpacity.toFixed(2)})`
      );
      root.style.setProperty(
        "--bg-sidebar",
        `rgba(${lightCanvas[0]}, ${lightCanvas[1]}, ${lightCanvas[2]}, ${sidebarOpacity.toFixed(2)})`
      );
      root.style.setProperty(
        "--bg-surface",
        `rgba(${lightSurf[0]}, ${lightSurf[1]}, ${lightSurf[2]}, ${opacity.toFixed(2)})`
      );
      root.style.setProperty(
        "--bg-surface-hover",
        `rgba(255, 255, 255, ${hoverOpacity.toFixed(2)})`
      );
      root.style.setProperty(
        "--bg-surface-strong",
        `rgba(255, 255, 255, ${strongOpacity.toFixed(2)})`
      );
      root.style.setProperty(
        "--ambient-top",
        `radial-gradient(ellipse 68% 54% at 16% -4%, rgba(${accentRgb[0]}, ${accentRgb[1]}, ${accentRgb[2]}, 0.34), transparent 66%)`
      );
      root.style.setProperty(
        "--ambient-right",
        `radial-gradient(ellipse 60% 56% at 88% 10%, rgba(${customRgb[0]}, ${customRgb[1]}, ${customRgb[2]}, 0.28), transparent 68%)`
      );
      root.style.setProperty(
        "--ambient-bottom",
        `radial-gradient(ellipse 68% 52% at 50% 106%, rgba(${accentSecRgbFallback(accentSecondaryRgb)}, 0.22), transparent 68%)`
      );
    }
  } else {
    const preset =
      SURFACE_PRESETS.find((p) => p.id === cfg.surface_preset) ??
      SURFACE_PRESETS[0];
    const canvas =
      effectiveTheme === "dark" ? preset.darkCanvas : preset.lightCanvas;
    const surf =
      effectiveTheme === "dark" ? preset.darkSurface : preset.lightSurface;
    const amb =
      effectiveTheme === "dark" ? preset.ambientDark : preset.ambientLight;

    root.style.setProperty(
      "--bg-canvas",
      `rgba(${canvas[0]}, ${canvas[1]}, ${canvas[2]}, ${
        effectiveTheme === "dark" ? 0.96 : 0.97
      })`
    );
    root.style.setProperty(
      "--bg-shell",
      `rgba(${effectiveTheme === "dark" ? canvas[0] : 236}, ${
        effectiveTheme === "dark" ? canvas[1] : 246
      }, ${effectiveTheme === "dark" ? canvas[2] : 255}, ${shellOpacity.toFixed(2)})`
    );
    root.style.setProperty(
      "--bg-sidebar",
      `rgba(${effectiveTheme === "dark" ? canvas[0] : Math.min(255, canvas[0] + 18)}, ${
        effectiveTheme === "dark" ? canvas[1] : Math.min(255, canvas[1] + 12)
      }, ${effectiveTheme === "dark" ? canvas[2] : Math.min(255, canvas[2] + 5)}, ${sidebarOpacity.toFixed(2)})`
    );
    root.style.setProperty(
      "--bg-surface",
      `rgba(${surf[0]}, ${surf[1]}, ${surf[2]}, ${opacity.toFixed(2)})`
    );
    root.style.setProperty(
      "--bg-surface-hover",
      effectiveTheme === "dark"
        ? `rgba(${Math.min(255, surf[0] + 12)}, ${Math.min(255, surf[1] + 22)}, ${Math.min(255, surf[2] + 34)}, ${hoverOpacity.toFixed(2)})`
        : `rgba(255, 255, 255, ${hoverOpacity.toFixed(2)})`
    );
    root.style.setProperty(
      "--bg-surface-strong",
      `rgba(${surf[0]}, ${surf[1]}, ${surf[2]}, ${strongOpacity.toFixed(2)})`
    );
    root.style.setProperty(
      "--ambient-top",
      `radial-gradient(ellipse 68% 52% at 18% -4%, ${amb[0]}, transparent 68%)`
    );
    root.style.setProperty(
      "--ambient-right",
      `radial-gradient(ellipse 58% 56% at 88% 12%, ${amb[1]}, transparent 70%)`
    );
    root.style.setProperty(
      "--ambient-bottom",
      `radial-gradient(ellipse 66% 52% at 54% 104%, ${amb[2]}, transparent 68%)`
    );
  }

  // 3. Blur, corner radius, typography scale, library card size & cover dimensions
  const blurPx = Math.max(6, Math.min(32, Math.round(cfg.glass_blur_px)));
  const radiusCard = Math.max(4, Math.min(24, Math.round(cfg.border_radius_px)));
  const radiusPanel = Math.min(28, radiusCard + 2);
  const radiusControl = Math.max(4, Math.round(radiusCard * 0.72));
  const fontScale = Math.max(85, Math.min(120, Math.round(cfg.font_scale_pct)));
  const cardSize = Math.max(145, Math.min(240, Math.round(cfg.card_size_px)));

  root.style.setProperty("--glass-blur", `${blurPx}px`);
  root.style.setProperty("--glass-blur-soft", `${Math.max(4, Math.round(blurPx * 0.75))}px`);
  root.style.setProperty("--radius-card", `${radiusCard}px`);
  root.style.setProperty("--radius-panel", `${radiusPanel}px`);
  root.style.setProperty("--radius-control", `${radiusControl}px`);
  root.style.setProperty("--library-card-min", `${cardSize}px`);
  root.style.setProperty("--cover-aspect-ratio", coverAspectToCss(cfg.cover_aspect));
  root.style.fontSize = `${((fontScale / 100) * 16).toFixed(2)}px`;

  return effectiveTheme;
}

function accentSecRgbFallback(rgb: [number, number, number]): string {
  return `${rgb[0]}, ${rgb[1]}, ${rgb[2]}`;
}
