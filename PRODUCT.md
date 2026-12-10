# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

Rust + Tauri v2 (Windows desktop `.exe` with React + TypeScript + Vite webview frontend, compiled natively for `x86_64-pc-windows-msvc`).

## Users

PC gamers on Windows managing games scattered across Steam, Xbox/Microsoft Store, Epic Games, GOG, Ubisoft, EA, Riot, Battle.net, and local standalone folders on multiple SSDs and HDDs.

## Product Purpose

**Nexus Game Hub** is a personal Windows desktop game launcher and library hub built in Rust + Tauri. It automatically discovers real games installed on the user's PC, allows manually adding any local `.exe`, monitors active gameplay hours even when games are launched directly outside Nexus, and displays real SSD/HD storage telemetry (total and free space) in a calm, responsive Liquid Glass interface.

## Positioning

Unlike store-locked launchers or static mock hubs, Nexus Game Hub unifies real local games across launchers and standalone folders into one lightweight native Windows `.exe` with always-on process-level playtime tracking (works even on direct game launch) and real hardware SSD/HD storage visibility.

## Operating Context

- Native Windows 10/11 desktop app (`.exe`) running alongside games and launchers.
- Background system-tray mode and optional Windows startup integration.
- Real-time background process polling to track playtime whenever any library executable is running, regardless of how it was launched.
- Portuguese (Brasil) UI copy throughout (`Início`, `Biblioteca`, `Instalados`, `Favoritos`, `Configurações`).

## Capabilities and Constraints

- **Local Game Scanner:** Reads real installed games from Steam (`libraryfolders.vdf`, `.acf` manifests, local `librarycache` artwork), XboxGames, Epic Games, GOG, Ubisoft, EA, Riot, Battle.net, and user-configured custom scan folders. Smartly excludes installers/redistributables/uninstallers.
- **Zero Fake Games:** Reference screenshot games (Red Dead Redemption 2, Forza Horizon 5, etc.) are strictly visual reference; the library must NEVER invent or seed fake games.
- **Manual `.exe` Addition:** Native file dialog to register any local executable with custom title, cover image, category, and launch arguments.
- **Always-On Playtime Counter:** Background Rust monitor counts playtime even when a tracked game is launched directly outside Nexus, persists atomically, and streams live updates to the UI.
- **Real SSD/HD Storage Telemetry:** Detects local drives (`SSD` vs `HD`) with real total, free, and used capacity.
- **Five Clear Tabs:** `Início`, `Biblioteca`, `Instalados`, `Favoritos`, and `Configurações`.
- **Dual Theme (Dark & Light) Liquid Glass, Zero Purple:** Translucent frosted-glass aesthetic with blue/azure/cyan/slate tones only — strictly NO purple, violet, or magenta anywhere in UI, icons, gradients, or logo.

## Brand Commitments

- Name: **Nexus Game Hub**
- Visual direction pinned by brief: **Liquid Glass** with transparencies, **Dark & Light themes**, **blue palette only (sem roxo)**, clean custom frameless window chrome, geometric Nexus infinity-loop emblem in pure blue/cyan tones.
- Language: Portuguese (Brasil).

## Evidence on Hand

- Reference UI composition provided by user (`media_1796777228760_c090644e.jpg`): 5-screen layout reference for `Início`, `Biblioteca`, `Instalados`, `Favoritos`, `Configurações`, and persistent left sidebar with `Armazenamento`. Palette must shift completely from the reference's purple highlights to pure blue/azure/cyan tones.
- Real installed PC hardware and games detected on host machine (`C:` Kingston 240GB SSD, `H:` SanDisk 1TB SSD, Steam library on `H:\SteamLibrary`, `XboxGames`, `H:\Jogos`, `H:\GTAVEnhanced`).

## Product Principles

1. **Product truth over mockups:** Every game, cover, byte of disk space, and minute of playtime must come from real Windows OS state.
2. **Zero friction while operating:** Launch, filter, favorite, add executables, and verify storage in one or two clicks.
3. **Always-on reliability:** Background playtime tracking and atomic persistence work silently whether games start from Nexus or directly from Windows.
4. **Pure blue Liquid Glass restraint:** Crisp layered translucency, high readability in both dark and light modes, zero purple anywhere.

## Accessibility & Inclusion

- High contrast text (WCAG AA >= 4.5:1 for body text) in both Dark Liquid Glass and Light Liquid Glass themes.
- Full keyboard focus visibility, clear tooltips, and `prefers-reduced-motion` support.
