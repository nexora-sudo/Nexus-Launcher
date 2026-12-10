export type GameSource =
  | "steam"
  | "xbox"
  | "epic"
  | "gog"
  | "ubisoft"
  | "ea"
  | "riot"
  | "rockstar"
  | "local_folder"
  | "manual";

export interface Game {
  id: string;
  title: string;
  executable_path: string;
  executable_name: string;
  match_executables: string[];
  install_dir: string;
  source: GameSource;
  source_id: string | null;
  category: string;
  playtime_seconds: number;
  last_played: string | null;
  added_at: string;
  size_bytes: number;
  drive_letter: string | null;
  is_favorite: boolean;
  is_installed: boolean;
  cover_path: string | null;
  hero_path: string | null;
  header_path?: string | null;
  cover_width?: number | null;
  cover_height?: number | null;
  cover_source?: string | null;
  manual_cover?: boolean;
  icon_data_url: string | null;
  launch_args: string;
  custom_title: boolean;
  is_running: boolean;
  current_session_seconds: number;
}

export interface DiskInfo {
  letter: string;
  mount_point: string;
  label: string;
  disk_type: string;
  total_bytes: number;
  free_bytes: number;
  used_bytes: number;
  used_percent: number;
}

export type ThemeMode = "dark" | "light" | "auto";
export type SurfacePreset = "ocean" | "glacier" | "deep_cobalt" | "slate" | "custom";
export type CoverAspect = "2:3" | "3:4" | "16:9" | "1:1";

export interface InterfaceSettings {
  theme_mode: ThemeMode;
  accent_color: string;
  surface_preset: SurfacePreset;
  custom_surface_color: string;
  glass_opacity: number;
  glass_blur_px: number;
  border_radius_px: number;
  font_scale_pct: number;
  card_size_px: number;
  cover_aspect: CoverAspect;
}

export interface AppSettings {
  theme: ThemeMode;
  start_with_windows: boolean;
  minimize_to_tray: boolean;
  auto_scan_on_startup: boolean;
  auto_fetch_covers: boolean;
  hide_tools_and_soundtracks: boolean;
  process_poll_interval_secs: number;
  custom_scan_dirs: string[];
  language: string;
  interface: InterfaceSettings;
}

export interface BootstrapState {
  games: Game[];
  disks: DiskInfo[];
  settings: AppSettings;
  last_scan_at: string | null;
  data_path: string;
}

export interface ScanResult {
  total_found: number;
  newly_added: number;
  updated: number;
  sources_checked: string[];
  games: Game[];
  scanned_at: string;
}

export interface AddManualGameInput {
  title: string;
  executable_path: string;
  category?: string;
  cover_path?: string;
  launch_args?: string;
}

export interface UpdateGameInput {
  id: string;
  title?: string;
  executable_path?: string;
  category?: string;
  cover_path?: string;
  hero_path?: string;
  launch_args?: string;
  is_favorite?: boolean;
}

export interface ActiveGameProgress {
  id: string;
  title: string;
  playtime_seconds: number;
  current_session_seconds: number;
  last_played: string | null;
  is_running: boolean;
}

export interface PlaytimeTickPayload {
  active_game_ids: string[];
  updates: ActiveGameProgress[];
  total_monitored_games: number;
  checked_at: string;
}

export interface GameCoverUpdatedPayload {
  game_id: string;
  cover_path: string | null;
  hero_path: string | null;
  header_path: string | null;
  cover_width: number | null;
  cover_height: number | null;
  cover_source: string | null;
  manual_cover: boolean;
}

export interface CoverSyncProgressPayload {
  total: number;
  completed: number;
  updated: number;
  in_progress: boolean;
}

export interface CoverCacheStats {
  cached_files: number;
  total_bytes: number;
  cache_dir: string;
  has_steamgriddb_key: boolean;
}

export type NavTab = "home" | "library" | "installed" | "favorites" | "settings";
export type SortKey = "name" | "playtime" | "recent" | "size";
