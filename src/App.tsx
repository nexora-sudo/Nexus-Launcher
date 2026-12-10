import { useCallback, useEffect, useMemo, useState } from "react";
import {
  addManualGame,
  clearManualCover,
  fetchGameCover,
  fetchMissingCovers,
  getBootstrapState,
  getDisks,
  getInitialTab,
  invalidateLocalImageCache,
  isTauriRuntime,
  launchGame,
  listenCoverSyncProgress,
  listenCoverUpdated,
  listenPlaytimeTick,
  listenTrayScan,
  openGameFolder,
  removeGame,
  scanGames,
  setManualCover,
  toggleFavorite,
  updateGame,
  updateSettings,
  windowControls,
} from "./api";
import { AddGameModal } from "./components/AddGameModal";
import { FavoritesView } from "./components/FavoritesView";
import { GameDetailDrawer } from "./components/GameDetailDrawer";
import { HomeView } from "./components/HomeView";
import { InstalledView } from "./components/InstalledView";
import { LibraryView } from "./components/LibraryView";
import { SettingsView, type SettingsSection } from "./components/SettingsView";
import { Sidebar } from "./components/Sidebar";
import { TopBar } from "./components/TopBar";
import {
  DEFAULT_INTERFACE_SETTINGS,
  applyInterfaceCustomization,
} from "./themeEngine";
import type {
  AddManualGameInput,
  AppSettings,
  CoverSyncProgressPayload,
  DiskInfo,
  Game,
  InterfaceSettings,
  NavTab,
  ThemeMode,
  UpdateGameInput,
} from "./types";

const DEFAULT_SETTINGS: AppSettings = {
  theme: "dark",
  start_with_windows: false,
  minimize_to_tray: true,
  auto_scan_on_startup: true,
  auto_fetch_covers: true,
  hide_tools_and_soundtracks: true,
  process_poll_interval_secs: 2,
  custom_scan_dirs: [],
  language: "pt-BR",
  interface: { ...DEFAULT_INTERFACE_SETTINGS },
};

interface ToastState {
  message: string;
  isError?: boolean;
}

export default function App() {
  const [activeTab, setActiveTab] = useState<NavTab>("home");
  const [settingsSection, setSettingsSection] = useState<SettingsSection>("general");
  const [games, setGames] = useState<Game[]>([]);
  const [disks, setDisks] = useState<DiskInfo[]>([]);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [effectiveTheme, setEffectiveTheme] = useState<"dark" | "light">("dark");
  const [lastScanAt, setLastScanAt] = useState<string | null>(null);
  const [dataPath, setDataPath] = useState<string>("");
  const [searchQuery, setSearchQuery] = useState("");
  const [loading, setLoading] = useState(true);
  const [scanning, setScanning] = useState(false);
  const [coverSync, setCoverSync] = useState<CoverSyncProgressPayload | null>(null);
  const [refreshingDisks, setRefreshingDisks] = useState(false);
  const [isMaximized, setIsMaximized] = useState(false);
  const [addModalOpen, setAddModalOpen] = useState(false);
  const [selectedGameId, setSelectedGameId] = useState<string | null>(null);
  const [toast, setToast] = useState<ToastState | null>(null);

  const showToast = useCallback((message: string, isError = false) => {
    setToast({ message, isError });
  }, []);

  useEffect(() => {
    if (!toast) return;
    const timer = window.setTimeout(() => setToast(null), 4000);
    return () => window.clearTimeout(timer);
  }, [toast]);

  // Apply full Liquid Glass interface customization live + track OS theme when mode == "auto"
  useEffect(() => {
    const resolved = applyInterfaceCustomization(settings.interface);
    setEffectiveTheme(resolved);

    if (settings.interface.theme_mode !== "auto" || !window.matchMedia) {
      return;
    }

    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onSystemChange = () => {
      const nextResolved = applyInterfaceCustomization(settings.interface);
      setEffectiveTheme(nextResolved);
    };
    mq.addEventListener("change", onSystemChange);
    return () => mq.removeEventListener("change", onSystemChange);
  }, [settings.interface]);

  // Initial load from Rust backend
  useEffect(() => {
    let active = true;
    if (!isTauriRuntime()) {
      setLoading(false);
      return;
    }

    (async () => {
      try {
        const [boot, maximized, initialTab] = await Promise.all([
          getBootstrapState(),
          windowControls.isMaximized(),
          getInitialTab().catch(() => null),
        ]);
        if (!active) return;

        const mergedSettings: AppSettings = {
          ...DEFAULT_SETTINGS,
          ...boot.settings,
          interface: {
            ...DEFAULT_INTERFACE_SETTINGS,
            ...(boot.settings.interface ?? {}),
          },
        };

        setGames(boot.games);
        setDisks(boot.disks);
        setSettings(mergedSettings);
        setLastScanAt(boot.last_scan_at);
        setDataPath(boot.data_path);
        setIsMaximized(maximized);

        if (initialTab === "settings:interface") {
          setActiveTab("settings");
          setSettingsSection("interface");
        } else if (
          initialTab === "home" ||
          initialTab === "library" ||
          initialTab === "installed" ||
          initialTab === "favorites" ||
          initialTab === "settings"
        ) {
          setActiveTab(initialTab);
        }
      } catch (err) {
        if (active) showToast(`Erro ao carregar Nexus: ${String(err)}`, true);
      } finally {
        if (active) setLoading(false);
      }
    })();

    return () => {
      active = false;
    };
  }, [showToast]);

  const handleScanNow = useCallback(async () => {
    if (!isTauriRuntime()) return;
    setScanning(true);
    try {
      const result = await scanGames();
      setGames(result.games);
      setLastScanAt(result.scanned_at);
      const freshDisks = await getDisks();
      setDisks(freshDisks);
      showToast(
        `Varredura concluída: ${result.total_found} jogo(s) na biblioteca (${result.newly_added} novo(s)).`
      );
    } catch (err) {
      showToast(`Falha ao escanear jogos: ${String(err)}`, true);
    } finally {
      setScanning(false);
    }
  }, [showToast]);

  // Live Rust events: playtime ticks, async cover downloads, tray actions
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlistenTick: (() => void) | null = null;
    let unlistenCover: (() => void) | null = null;
    let unlistenCoverProg: (() => void) | null = null;
    let unlistenTray: (() => void) | null = null;

    listenPlaytimeTick((payload) => {
      const updateMap = new Map(payload.updates.map((u) => [u.id, u]));
      const activeSet = new Set(payload.active_game_ids);

      setGames((prev) => {
        let changed = false;
        const next = prev.map((g) => {
          const upd = updateMap.get(g.id);
          const runningNow = activeSet.has(g.id);
          if (upd) {
            changed = true;
            return {
              ...g,
              playtime_seconds: upd.playtime_seconds,
              current_session_seconds: upd.current_session_seconds,
              last_played: upd.last_played ?? g.last_played,
              is_running: upd.is_running,
            };
          }
          if (g.is_running !== runningNow) {
            changed = true;
            return {
              ...g,
              is_running: runningNow,
              current_session_seconds: runningNow ? g.current_session_seconds : 0,
            };
          }
          return g;
        });
        return changed ? next : prev;
      });
    }).then((fn) => {
      unlistenTick = fn;
    });

    listenCoverUpdated((payload) => {
      setGames((prev) =>
        prev.map((g) =>
          g.id === payload.game_id
            ? {
                ...g,
                cover_path: payload.cover_path,
                hero_path: payload.hero_path ?? g.hero_path,
                header_path: payload.header_path ?? g.header_path,
                cover_width: payload.cover_width,
                cover_height: payload.cover_height,
                cover_source: payload.cover_source,
                manual_cover: payload.manual_cover,
              }
            : g
        )
      );
    }).then((fn) => {
      unlistenCover = fn;
    });

    listenCoverSyncProgress((payload) => {
      setCoverSync(payload.in_progress ? payload : null);
    }).then((fn) => {
      unlistenCoverProg = fn;
    });

    listenTrayScan(() => {
      void handleScanNow();
    }).then((fn) => {
      unlistenTray = fn;
    });

    return () => {
      unlistenTick?.();
      unlistenCover?.();
      unlistenCoverProg?.();
      unlistenTray?.();
    };
  }, [handleScanNow]);

  // Keyboard navigation shortcuts (Ctrl+1..5 for tabs, Ctrl+K for search, Escape for modals)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.ctrlKey && !e.altKey) {
        if (e.key === "1") {
          e.preventDefault();
          setActiveTab("home");
        } else if (e.key === "2") {
          e.preventDefault();
          setActiveTab("library");
        } else if (e.key === "3") {
          e.preventDefault();
          setActiveTab("installed");
        } else if (e.key === "4") {
          e.preventDefault();
          setActiveTab("favorites");
        } else if (e.key === "5") {
          e.preventDefault();
          setActiveTab("settings");
        } else if (e.key.toLowerCase() === "k") {
          e.preventDefault();
          const input = document.querySelector<HTMLInputElement>(".search-input");
          input?.focus();
        }
      } else if (e.key === "Escape") {
        setAddModalOpen(false);
        setSelectedGameId(null);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  // Periodically refresh SSD/HD disk telemetry every 30s
  useEffect(() => {
    if (!isTauriRuntime()) return;
    const id = window.setInterval(async () => {
      try {
        const fresh = await getDisks();
        setDisks(fresh);
      } catch {
        // Ignore transient disk polling errors
      }
    }, 30000);
    return () => window.clearInterval(id);
  }, []);

  const handleRefreshDisks = useCallback(async () => {
    if (!isTauriRuntime()) return;
    setRefreshingDisks(true);
    try {
      const fresh = await getDisks();
      setDisks(fresh);
    } catch (err) {
      showToast(`Erro ao ler discos: ${String(err)}`, true);
    } finally {
      setRefreshingDisks(false);
    }
  }, [showToast]);

  const handleFetchMissingCovers = useCallback(
    async (force = false) => {
      if (!isTauriRuntime()) return;
      try {
        const started = await fetchMissingCovers(force);
        if (started) {
          showToast("Buscando capas de alta resolução em segundo plano...");
        } else {
          showToast("Uma atualização de capas já está em andamento.");
        }
      } catch (err) {
        showToast(`Erro ao buscar capas: ${String(err)}`, true);
      }
    },
    [showToast]
  );

  const handleFetchSingleCover = useCallback(
    async (game: Game) => {
      const updated = await fetchGameCover(game.id, true);
      invalidateLocalImageCache(updated.cover_path);
      setGames((prev) => prev.map((g) => (g.id === updated.id ? updated : g)));
      showToast(
        `Capa atualizada para "${updated.title}" (${updated.cover_width ?? "?"}×${updated.cover_height ?? "?"} px).`
      );
    },
    [showToast]
  );

  const handleSetManualCover = useCallback(
    async (game: Game, imagePath: string) => {
      const updated = await setManualCover(game.id, imagePath);
      invalidateLocalImageCache(updated.cover_path);
      setGames((prev) => prev.map((g) => (g.id === updated.id ? updated : g)));
      showToast(`Capa personalizada salva para "${updated.title}".`);
    },
    [showToast]
  );

  const handleClearManualCover = useCallback(
    async (game: Game) => {
      const updated = await clearManualCover(game.id);
      setGames((prev) => prev.map((g) => (g.id === updated.id ? updated : g)));
      showToast(`Capa manual removida de "${updated.title}".`);
    },
    [showToast]
  );

  const handleAddManual = useCallback(
    async (input: AddManualGameInput) => {
      const created = await addManualGame(input);
      setGames((prev) => [created, ...prev]);
      showToast(`"${created.title}" adicionado à biblioteca!`);
    },
    [showToast]
  );

  const handleUpdateGame = useCallback(
    async (input: UpdateGameInput) => {
      const updated = await updateGame(input);
      setGames((prev) => prev.map((g) => (g.id === updated.id ? updated : g)));
      showToast(`Alterações salvas para "${updated.title}".`);
    },
    [showToast]
  );

  const handleToggleFavorite = useCallback(
    async (game: Game) => {
      try {
        const updated = await toggleFavorite(game.id);
        setGames((prev) => prev.map((g) => (g.id === updated.id ? updated : g)));
      } catch (err) {
        showToast(`Erro ao atualizar favorito: ${String(err)}`, true);
      }
    },
    [showToast]
  );

  const handleRemoveGame = useCallback(
    async (game: Game) => {
      try {
        await removeGame(game.id);
        setGames((prev) => prev.filter((g) => g.id !== game.id));
        if (selectedGameId === game.id) {
          setSelectedGameId(null);
        }
        showToast(`"${game.title}" removido da biblioteca.`);
      } catch (err) {
        showToast(`Erro ao remover jogo: ${String(err)}`, true);
      }
    },
    [selectedGameId, showToast]
  );

  const handlePlayGame = useCallback(
    async (game: Game) => {
      try {
        await launchGame(game.id);
        showToast(`Iniciando "${game.title}"... Contador de horas monitorando.`);
      } catch (err) {
        showToast(String(err), true);
      }
    },
    [showToast]
  );

  const handleOpenFolder = useCallback(
    async (game: Game) => {
      try {
        await openGameFolder(game.executable_path || game.install_dir);
      } catch (err) {
        showToast(String(err), true);
      }
    },
    [showToast]
  );

  const handlePreviewInterface = useCallback((nextInterface: InterfaceSettings) => {
    setSettings((prev) => ({
      ...prev,
      theme: nextInterface.theme_mode,
      interface: nextInterface,
    }));
  }, []);

  const handleUpdateSettings = useCallback(
    async (next: AppSettings) => {
      setSettings(next);
      if (!isTauriRuntime()) return;
      try {
        const persisted = await updateSettings(next);
        setSettings({
          ...DEFAULT_SETTINGS,
          ...persisted,
          interface: {
            ...DEFAULT_INTERFACE_SETTINGS,
            ...(persisted.interface ?? {}),
          },
        });
      } catch (err) {
        showToast(`Erro ao salvar configuração: ${String(err)}`, true);
      }
    },
    [showToast]
  );

  const handleCycleThemeMode = useCallback(() => {
    const order: ThemeMode[] = ["dark", "light", "auto"];
    const idx = order.indexOf(settings.interface.theme_mode);
    const nextMode = order[(idx + 1) % order.length];
    void handleUpdateSettings({
      ...settings,
      theme: nextMode,
      interface: {
        ...settings.interface,
        theme_mode: nextMode,
      },
    });
  }, [settings, handleUpdateSettings]);

  const runningGames = useMemo(() => games.filter((g) => g.is_running), [games]);
  const installedCount = useMemo(
    () => games.filter((g) => g.is_installed).length,
    [games]
  );
  const favoritesCount = useMemo(
    () => games.filter((g) => g.is_favorite).length,
    [games]
  );
  const selectedGame = useMemo(
    () => games.find((g) => g.id === selectedGameId) ?? null,
    [games, selectedGameId]
  );

  const filteredHomeGames = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return games;
    return games.filter(
      (g) =>
        g.title.toLowerCase().includes(q) ||
        g.category.toLowerCase().includes(q) ||
        g.executable_name.toLowerCase().includes(q)
    );
  }, [games, searchQuery]);

  return (
    <div className={`nexus-shell ${isMaximized ? "is-maximized" : ""}`}>
      <Sidebar
        activeTab={activeTab}
        onSelectTab={setActiveTab}
        disks={disks}
        onRefreshDisks={handleRefreshDisks}
        refreshingDisks={refreshingDisks}
        totalGames={games.length}
        installedCount={installedCount}
        favoritesCount={favoritesCount}
        runningGamesCount={runningGames.length}
        activeGameTitle={runningGames[0]?.title ?? null}
      />

      <div className="nexus-main">
        <TopBar
          searchQuery={searchQuery}
          onSearchChange={(q) => {
            setSearchQuery(q);
            if (q.trim() && activeTab === "settings") {
              setActiveTab("library");
            }
          }}
          themeMode={settings.interface.theme_mode}
          effectiveTheme={effectiveTheme}
          onCycleThemeMode={handleCycleThemeMode}
          onOpenAddModal={() => setAddModalOpen(true)}
          onScanNow={handleScanNow}
          scanning={scanning}
          coverSync={coverSync}
          isMaximized={isMaximized}
          onMaximizedChange={setIsMaximized}
          runningGames={runningGames}
          lastScanAt={lastScanAt}
        />

        <main className="nexus-stage">
          {loading ? (
            <div className="empty-state" style={{ marginTop: "32px" }}>
              <h3>Carregando biblioteca local e discos...</h3>
              <p>Lendo SSDs/HDs do Windows e jogos instalados no computador.</p>
            </div>
          ) : (
            <>
              {activeTab === "home" && (
                <HomeView
                  games={filteredHomeGames}
                  onPlayGame={handlePlayGame}
                  onSelectGame={(g) => setSelectedGameId(g.id)}
                  onToggleFavorite={handleToggleFavorite}
                  onOpenAddModal={() => setAddModalOpen(true)}
                  onScanNow={handleScanNow}
                  onGoToLibrary={() => setActiveTab("library")}
                  scanning={scanning}
                />
              )}

              {activeTab === "library" && (
                <LibraryView
                  games={games}
                  searchQuery={searchQuery}
                  onPlayGame={handlePlayGame}
                  onSelectGame={(g) => setSelectedGameId(g.id)}
                  onToggleFavorite={handleToggleFavorite}
                />
              )}

              {activeTab === "installed" && (
                <InstalledView
                  games={games}
                  globalSearch={searchQuery}
                  onPlayGame={handlePlayGame}
                  onSelectGame={(g) => setSelectedGameId(g.id)}
                  onToggleFavorite={handleToggleFavorite}
                  onOpenFolder={handleOpenFolder}
                  onRemoveGame={handleRemoveGame}
                />
              )}

              {activeTab === "favorites" && (
                <FavoritesView
                  games={games}
                  searchQuery={searchQuery}
                  onPlayGame={handlePlayGame}
                  onSelectGame={(g) => setSelectedGameId(g.id)}
                  onToggleFavorite={handleToggleFavorite}
                  onGoToLibrary={() => setActiveTab("library")}
                />
              )}

              {activeTab === "settings" && (
                <SettingsView
                  settings={settings}
                  onUpdateSettings={handleUpdateSettings}
                  onPreviewInterface={handlePreviewInterface}
                  onScanNow={handleScanNow}
                  onFetchMissingCovers={handleFetchMissingCovers}
                  scanning={scanning}
                  coverSync={coverSync}
                  lastScanAt={lastScanAt}
                  dataPath={dataPath}
                  games={games}
                  initialSection={settingsSection}
                  onNotify={showToast}
                />
              )}
            </>
          )}
        </main>
      </div>

      {addModalOpen && (
        <AddGameModal
          onClose={() => setAddModalOpen(false)}
          onSubmit={handleAddManual}
        />
      )}

      {selectedGame && (
        <GameDetailDrawer
          game={selectedGame}
          onClose={() => setSelectedGameId(null)}
          onPlay={handlePlayGame}
          onToggleFavorite={handleToggleFavorite}
          onOpenFolder={handleOpenFolder}
          onSave={handleUpdateGame}
          onRemove={handleRemoveGame}
          onFetchCoverOnline={handleFetchSingleCover}
          onSetManualCover={handleSetManualCover}
          onClearManualCover={handleClearManualCover}
        />
      )}

      {toast && (
        <div
          className={`toast-banner ${toast.isError ? "error" : ""}`}
          role="status"
          aria-live="polite"
        >
          <span>{toast.message}</span>
        </div>
      )}
    </div>
  );
}
