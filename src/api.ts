import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AddManualGameInput,
  AppSettings,
  BootstrapState,
  CoverCacheStats,
  CoverSyncProgressPayload,
  DiskInfo,
  Game,
  GameCoverUpdatedPayload,
  GameSource,
  PlaytimeTickPayload,
  ScanResult,
  UpdateGameInput,
} from "./types";

export const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const imageCache = new Map<string, string>();
const inflightImages = new Map<string, Promise<string | null>>();

export function invalidateLocalImageCache(path: string | null | undefined): void {
  if (!path) return;
  imageCache.delete(path);
  inflightImages.delete(path);
}

export function clearLocalImageMemoryCache(): void {
  imageCache.clear();
  inflightImages.clear();
}

export async function loadLocalImage(
  path: string | null,
  cacheBustKey?: string
): Promise<string | null> {
  if (!path) return null;
  const key = cacheBustKey ? `${path}#${cacheBustKey}` : path;
  if (imageCache.has(key)) {
    return imageCache.get(key) ?? null;
  }
  if (!isTauriRuntime()) {
    return null;
  }
  if (inflightImages.has(key)) {
    return inflightImages.get(key)!;
  }

  const req = invoke<string>("read_image_data_url", { path })
    .then((dataUrl) => {
      // Keep memory cache bounded cleanly for large libraries
      if (imageCache.size > 300) {
        const firstKey = imageCache.keys().next().value;
        if (firstKey) imageCache.delete(firstKey);
      }
      imageCache.set(key, dataUrl);
      inflightImages.delete(key);
      return dataUrl;
    })
    .catch(() => {
      inflightImages.delete(key);
      return null;
    });

  inflightImages.set(key, req);
  return req;
}

export async function getBootstrapState(): Promise<BootstrapState> {
  return invoke<BootstrapState>("get_bootstrap_state");
}

export async function getInitialTab(): Promise<string | null> {
  return invoke<string | null>("get_initial_tab");
}

export async function getDisks(): Promise<DiskInfo[]> {
  return invoke<DiskInfo[]>("get_disks");
}

export async function scanGames(): Promise<ScanResult> {
  return invoke<ScanResult>("scan_games");
}

export async function addManualGame(input: AddManualGameInput): Promise<Game> {
  return invoke<Game>("add_manual_game", { input });
}

export async function updateGame(input: UpdateGameInput): Promise<Game> {
  return invoke<Game>("update_game", { input });
}

export async function setManualCover(id: string, imagePath: string): Promise<Game> {
  return invoke<Game>("set_manual_cover", { id, imagePath });
}

export async function clearManualCover(id: string): Promise<Game> {
  return invoke<Game>("clear_manual_cover", { id });
}

export async function fetchMissingCovers(force = false): Promise<boolean> {
  return invoke<boolean>("fetch_missing_covers", { force });
}

export async function fetchGameCover(id: string, force = true): Promise<Game> {
  return invoke<Game>("fetch_game_cover", { id, force });
}

export async function getCoverCacheStats(): Promise<CoverCacheStats> {
  return invoke<CoverCacheStats>("get_cover_cache_stats");
}

export async function clearCoverCache(): Promise<number> {
  clearLocalImageMemoryCache();
  return invoke<number>("clear_cover_cache");
}

export async function setSteamGridDbApiKey(apiKey: string): Promise<boolean> {
  return invoke<boolean>("set_steamgriddb_api_key", { apiKey });
}

export async function toggleFavorite(id: string): Promise<Game> {
  return invoke<Game>("toggle_favorite", { id });
}

export async function removeGame(id: string): Promise<void> {
  return invoke<void>("remove_game", { id });
}

export async function launchGame(id: string): Promise<number> {
  return invoke<number>("launch_game", { id });
}

export async function openGameFolder(path: string): Promise<void> {
  return invoke<void>("open_game_folder", { path });
}

export async function updateSettings(settings: AppSettings): Promise<AppSettings> {
  return invoke<AppSettings>("update_settings", { settings });
}

export async function listenPlaytimeTick(
  handler: (payload: PlaytimeTickPayload) => void
): Promise<UnlistenFn> {
  return listen<PlaytimeTickPayload>("playtime-tick", (event) => {
    handler(event.payload);
  });
}

export async function listenCoverUpdated(
  handler: (payload: GameCoverUpdatedPayload) => void
): Promise<UnlistenFn> {
  return listen<GameCoverUpdatedPayload>("game-cover-updated", (event) => {
    if (event.payload.cover_path) {
      invalidateLocalImageCache(event.payload.cover_path);
    }
    handler(event.payload);
  });
}

export async function listenCoverSyncProgress(
  handler: (payload: CoverSyncProgressPayload) => void
): Promise<UnlistenFn> {
  return listen<CoverSyncProgressPayload>("cover-sync-progress", (event) => {
    handler(event.payload);
  });
}

export async function listenTrayScan(handler: () => void): Promise<UnlistenFn> {
  return listen("tray-request-scan", () => handler());
}

export async function pickExecutableFile(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await open({
    title: "Selecionar executável do jogo",
    multiple: false,
    directory: false,
    filters: [
      {
        name: "Executáveis Windows",
        extensions: ["exe", "bat", "cmd", "lnk"],
      },
    ],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickImageFile(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await open({
    title: "Selecionar imagem de capa",
    multiple: false,
    directory: false,
    filters: [
      {
        name: "Imagens",
        extensions: ["png", "jpg", "jpeg", "webp", "bmp"],
      },
    ],
  });
  return typeof selected === "string" ? selected : null;
}

export async function pickDirectory(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await open({
    title: "Selecionar pasta de jogos",
    multiple: false,
    directory: true,
  });
  return typeof selected === "string" ? selected : null;
}

export const windowControls = {
  minimize: async () => {
    if (isTauriRuntime()) await getCurrentWindow().minimize();
  },
  toggleMaximize: async (): Promise<boolean> => {
    if (!isTauriRuntime()) return false;
    const win = getCurrentWindow();
    await win.toggleMaximize();
    return win.isMaximized();
  },
  isMaximized: async (): Promise<boolean> => {
    if (!isTauriRuntime()) return false;
    return getCurrentWindow().isMaximized();
  },
  close: async () => {
    if (isTauriRuntime()) await getCurrentWindow().close();
  },
  startDragging: async () => {
    if (isTauriRuntime()) await getCurrentWindow().startDragging();
  },
};

export function formatPlaytime(seconds: number): string {
  if (!seconds || seconds <= 0) return "0 min";
  const hours = Math.floor(seconds / 3600);
  const mins = Math.floor((seconds % 3600) / 60);
  const secs = seconds % 60;
  if (hours > 0) {
    return `${hours} h ${String(mins).padStart(2, "0")} min`;
  }
  if (mins > 0) {
    return `${mins} min ${secs > 0 && mins < 10 ? `${secs}s` : ""}`.trim();
  }
  return `${secs} seg`;
}

export function formatSessionClock(seconds: number): string {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = seconds % 60;
  if (h > 0) {
    return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  }
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "0 MB";
  const gb = bytes / (1024 * 1024 * 1024);
  if (gb >= 1000) {
    const tb = gb / 1024;
    return `${tb.toFixed(2).replace(".", ",")} TB`;
  }
  if (gb >= 1) {
    return `${gb.toFixed(1).replace(".", ",")} GB`;
  }
  const mb = bytes / (1024 * 1024);
  if (mb >= 1) {
    return `${mb.toFixed(0)} MB`;
  }
  const kb = bytes / 1024;
  return `${kb.toFixed(0)} KB`;
}

export function sourceLabel(source: GameSource): string {
  switch (source) {
    case "steam":
      return "Steam";
    case "xbox":
      return "Xbox / PC";
    case "epic":
      return "Epic Games";
    case "gog":
      return "GOG Galaxy";
    case "ubisoft":
      return "Ubisoft";
    case "ea":
      return "EA App";
    case "riot":
      return "Riot Games";
    case "rockstar":
      return "Rockstar";
    case "local_folder":
      return "Pasta Local";
    case "manual":
      return "Manual";
  }
}

export function formatLastPlayed(iso: string | null): string {
  if (!iso) return "Nunca jogado";
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return "Recente";
  const diffMs = Date.now() - date.getTime();
  const diffMin = Math.floor(diffMs / 60000);
  if (diffMin < 1) return "Agora mesmo";
  if (diffMin < 60) return `Há ${diffMin} min`;
  const diffHours = Math.floor(diffMin / 60);
  if (diffHours < 24) return `Há ${diffHours} h`;
  const diffDays = Math.floor(diffHours / 24);
  if (diffDays === 1) return "Ontem";
  if (diffDays < 7) return `Há ${diffDays} dias`;
  return date.toLocaleDateString("pt-BR", {
    day: "2-digit",
    month: "short",
    year: "numeric",
  });
}
