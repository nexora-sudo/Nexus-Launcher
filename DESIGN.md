---
name: Nexus Game Hub
description: Pure blue Liquid Glass Windows desktop game hub (Dark & Light themes, zero purple)
colors:
  sapphire-primary: "#1261d1"
  cerulean-secondary: "#0273b8"
  glacier-cyan: "#38bdf8"
  cobalt-light-primary: "#0a58c2"
  cobalt-light-secondary: "#026aa7"
  midnight-canvas: "rgba(5, 14, 28, 0.96)"
  midnight-glass: "rgba(13, 34, 62, 0.48)"
  glacier-canvas: "rgba(206, 229, 250, 0.97)"
  glacier-glass: "rgba(255, 255, 255, 0.56)"
  ink-dark-primary: "#eef6ff"
  ink-dark-secondary: "#a8c9ea"
  ink-dark-muted: "#7da2c9"
  ink-light-primary: "#091a30"
  ink-light-secondary: "#2a4768"
  ink-light-muted: "#3c587a"
  live-emerald: "#10b981"
  star-amber: "#fbbf24"
typography:
  display:
    fontFamily: "Sora Variable, Sora, system-ui, sans-serif"
    fontSize: "2.25rem"
    fontWeight: 700
    lineHeight: 1.08
    letterSpacing: "-0.03em"
  headline:
    fontFamily: "Sora Variable, Sora, system-ui, sans-serif"
    fontSize: "1.48rem"
    fontWeight: 700
    lineHeight: 1.2
    letterSpacing: "-0.025em"
  title:
    fontFamily: "Sora Variable, Sora, system-ui, sans-serif"
    fontSize: "1.04rem"
    fontWeight: 600
    lineHeight: 1.3
    letterSpacing: "-0.015em"
  body:
    fontFamily: "Figtree Variable, Figtree, system-ui, sans-serif"
    fontSize: "0.88rem"
    fontWeight: 400
    lineHeight: 1.45
    letterSpacing: "normal"
  label:
    fontFamily: "Figtree Variable, Figtree, system-ui, sans-serif"
    fontSize: "0.82rem"
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: "normal"
rounded:
  control: "10px"
  card: "14px"
  panel: "16px"
  window: "16px"
  pill: "999px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "14px"
  lg: "22px"
  xl: "28px"
components:
  button-primary:
    backgroundColor: "{colors.sapphire-primary}"
    textColor: "{colors.ink-dark-primary}"
    rounded: "{rounded.pill}"
    height: "38px"
    padding: "0 18px"
  button-glass:
    backgroundColor: "{colors.midnight-glass}"
    textColor: "{colors.ink-dark-primary}"
    rounded: "{rounded.control}"
    height: "34px"
    padding: "0 13px"
  input-search:
    backgroundColor: "{colors.midnight-glass}"
    textColor: "{colors.ink-dark-primary}"
    rounded: "{rounded.pill}"
    height: "38px"
    padding: "0 34px 0 38px"
  nav-active:
    backgroundColor: "{colors.sapphire-primary}"
    textColor: "{colors.ink-dark-primary}"
    rounded: "12px"
    padding: "10px 13px"
  card-glass:
    backgroundColor: "{colors.midnight-glass}"
    textColor: "{colors.ink-dark-primary}"
    rounded: "{rounded.card}"
    padding: "11px 13px"
---

# Design System: Nexus Game Hub

## Overview

**Creative North Star: "The Refracted Azure Cockpit"**

Nexus Game Hub translates Windows desktop game management into a calm, refractive Liquid Glass instrument. Every surface sits over luminous sapphire-to-glacier ambient caustics, letting frosted layers separate navigation, hardware storage telemetry, active play sessions, and game libraries without opaque chrome clutter. Both Dark Liquid Glass (deep ocean midnight navy) and Light Liquid Glass (crystalline glacier frost) obey one strict visual doctrine: pure blue, azure, cyan, and slate hues only — zero purple, violet, or magenta anywhere in controls, backgrounds, icons, or brand geometry.

Because Nexus is an **Operate** surface used daily alongside running PC games, clarity and speed always outrank ornament. All numbers (playtime, live session clocks, SSD/HD capacities) use tabular numerals, real local hardware and game data replace synthetic mockups, and every interactive element responds within 160–220ms.

**Key Characteristics:**
- Multi-layer frosted glass surfaces (`backdrop-filter: blur(18px) saturate(165%)`) with specular hairline top rims over diffused blue ambient caustics.
- Dual Dark & Light Liquid Glass themes sharing identical topology, affordances, and ≥ 4.5:1 WCAG AA legibility.
- Offline self-hosted `Sora Variable` display headings paired with `Figtree Variable` UI controls and tabular data.
- Strictly zero-purple hue discipline (active accent range `189°–221°`).

## Colors

The palette is a disciplined pure-blue glass spectrum paired with semantic emerald for active gameplay sessions and warm amber strictly for favorite stars and low-storage warnings.

### Primary
- **Sapphire Core** (`#1261d1` dark / `#0a58c2` light): Leads primary action gradients (`Jogar`, active sidebar tab, active filter pills, checked switches).
- **Cerulean Depth** (`#0273b8` dark / `#026aa7` light): Secondary stop on primary gradients, tuned deep enough to sustain ≥ 5.0:1 white text contrast across the entire button width.

### Secondary
- **Glacier Cyan** (`#38bdf8` dark / `#0284c7` light): Highlights focus rings, active disk storage bars, source tags, and link actions.
- **Live Emerald** (`#10b981` dark / `#059669` light): Reserved exclusively for live background playtime detection (`Jogando agora`, active session pulse).
- **Favorite Amber** (`#fbbf24` dark / `#d97706` light): Reserved for starred favorite badges and >88% disk capacity bars.

### Neutral
- **Midnight Ocean & Glacier Frost Grounds** (`rgba(5, 14, 28, 0.96)` dark / `rgba(206, 229, 250, 0.97)` light): Window backdrop carrying soft radial sapphire/sky caustics.
- **Frosted Glass Surfaces** (`rgba(13, 34, 62, 0.48)` dark / `rgba(255, 255, 255, 0.56)` light): Translucent panels, cards, list rows, and settings containers.
- **High-Contrast Inks**: Ice white (`#eef6ff`) and sky slate (`#a8c9ea` / `#7da2c9`) on dark; deep navy ink (`#091a30`) and steel blue (`#2a4768` / `#3c587a`) on light.

### Named Rules
**The Zero-Purple Doctrine.** No surface, gradient, icon, logo stop, or glow may enter the violet/purple/magenta hue band (`245°–330°`). Every brand and accent hue stays strictly between `189°` (glacier cyan) and `221°` (sapphire blue).

**The Full-Gradient Contrast Rule.** White text on primary blue gradients must hold ≥ 4.5:1 WCAG AA contrast at both gradient endpoints, never fading into pale cyan behind white labels.

## Typography

**Display Font:** `Sora Variable` (self-hosted offline `.woff2`, fallback `system-ui, sans-serif`)
**Body Font:** `Figtree Variable` (self-hosted offline `.woff2`, fallback `system-ui, -apple-system, sans-serif`)
**Path/Code Font:** `Consolas`, `Cascadia Mono`, monospace (strictly for real Windows paths and executable lists)

**Character:** Optical geometric display clarity (`Sora`) meets compact, high-legibility UI ergonomics (`Figtree`) with `font-variant-numeric: tabular-nums` on every playtime clock, counter, and GB/TB figure.

### Hierarchy
- **Display** (`700`, `2.25rem`, `1.08` leading, `-0.03em` tracking): Featured Hero game title in `Início`.
- **Headline** (`700`, `1.48rem`, `1.2` leading, `-0.025em` tracking): Tab headings (`Biblioteca`, `Instalados`, `Favoritos`, `Configurações`).
- **Title** (`600`, `1.04rem`, `1.3` leading, `-0.015em` tracking): Section titles (`Continuar Jogando`, settings panel headers, brand name).
- **Body** (`400–500`, `0.86rem–0.90rem`, `1.45` leading): Settings descriptions, empty state guidance, metadata lines (constrained to `62ch`).
- **Label** (`600`, `0.74rem–0.82rem`, `1.2` leading): Navigation items, filter pills, storage telemetry rows, source badges.

### Named Rules
**The No-Eyebrow Rule.** Never stack pill badges or kickers above a page or hero heading; metadata belongs cleanly beneath the title or anchored as a corner telemetry badge.

## Layout

Fixed two-column desktop cockpit (`248px` persistent frosted sidebar + `minmax(0, 1fr)` main glass stage) inside a frameless custom-chrome window (`1340x840` default, `1020x660` minimum).

- Top bar height is fixed at `62px` (`data-tauri-drag-region`) housing global search, quick actions (`+ Adicionar .exe`, `Escanear PC`, Theme toggle, Activity monitor), and native Windows minimize/maximize/close controls.
- `Início` frames a `312px` Hero showcase, a single 4-column `Continuar Jogando` shelf (`repeat(4, minmax(0, 1fr))`), and an above-the-fold operational summary strip.
- `Biblioteca` and `Favoritos` use an auto-filling `3:4` portrait poster grid (`repeat(auto-fill, minmax(172px, 1fr))`, `15px` gap).
- `Configurações` uses a split `220px` sub-navigation rail paired with a single glass settings card.

## Elevation & Depth

Depth is conveyed through **refractive translucency + specular hairline rims + soft ambient drop shadows** rather than heavy solid borders or opaque card stacking.

### Shadow Vocabulary
- **Window & Hero Glass** (`box-shadow: 0 22px 50px rgba(2, 8, 18, 0.56)` dark / `0 20px 44px rgba(10, 44, 88, 0.14)` light): Grounds elevated overlays, modals, and the Hero stage.
- **Interactive Card Lift** (`box-shadow: 0 10px 28px rgba(2, 9, 20, 0.38)` dark / `0 8px 24px rgba(10, 50, 102, 0.10)` light): Anchors game cards with a subtle `-3px` to `-4px` hover lift.
- **Specular Top Rim** (`box-shadow: inset 0 1px 0 var(--glass-specular)`): Simulates top-edge light catching bevelled frosted glass.

## Shapes

Consistent softened geometry: `16px` window and panel corners, `14px` cards and list rows, `10px` secondary buttons and text inputs, and full `999px` capsules for primary `Jogar` CTAs, search inputs, filter pills, and telemetry status badges.

## Components

### Buttons
- **Primary (`Jogar`):** Full pill (`999px`), `38px` height (`33px` compact), `18px` horizontal padding, sapphire-to-cerulean gradient, top specular highlight, crisp white label.
- **Secondary Glass (`+ Adicionar .exe`, `Escanear PC`):** Soft square (`10px`), `34px` height, translucent frosted fill with `backdrop-filter: blur(14px)` and hairline glass border.
- **Hero Secondary (`Detalhes`):** Matches full-pill geometry (`999px`, `38px` height) over dark frosted backdrop.

### Inputs & Selects
- **Search Input:** Pill (`999px`), `38px` height, `backdrop-filter: blur(14px)`, magnifying glass pinned at `z-index: 2` so it never sinks beneath the frosted layer.
- **Glass Select:** Custom `appearance: none`, `36px` height, `34px` right padding with themed inline SVG chevron.

### Cards & Fallback Artwork
- **Game Posters & Shelf Cards:** Translucent glass footer over full-bleed real Steam/Xbox artwork; executables without cover art display their real extracted Windows `.exe` icon centered on a sapphire glass gradient (never repeating the title inside the poster).
- **Hero Fallback Stage:** Right-aligned frosted glass crest pedestal (`122x122px`) keeping the left hero typography unobstructed.

### Navigation & Armazenamento
- **Sidebar Nav:** `12px` rounded rows; active state fills with the sapphire-cerulean gradient and luminous count badge.
- **Armazenamento Panel:** Content-fitted frosted card listing real Windows SSD/HD drives (`SSD (C:)`, `SSD (H:)`, `HD (...)`) with free/total capacity and GPU-composited (`transform: scaleX`) capacity bars.

## Do's and Don'ts

### Do:
- **Do** keep every accent hue strictly within the blue/cyan spectrum (`189°–221°`) and verify via `scripts/audit-no-purple.mjs`.
- **Do** pair `backdrop-filter: blur(18px) saturate(165%)` with specular top edges (`inset 0 1px 0 var(--glass-specular)`) on every glass container.
- **Do** animate progress bars and card lifts using GPU-composited `transform` and `opacity` only (`160–220ms cubic-bezier(0.22, 1, 0.36, 1)`).
- **Do** display only real local PC games, real extracted icons/covers, and real Windows disk/playtime telemetry.

### Don't:
- **Don't** introduce purple, violet, indigo-violet, or magenta hues anywhere in CSS, icons, or SVGs.
- **Don't** place pill badges or eyebrow kickers above `<h1>` headings.
- **Don't** duplicate game titles inside fallback poster artwork when the card footer or hero heading already prints the title.
- **Don't** invent placeholder/reference games in the user's library.
