import {
  Activity,
  Check,
  FolderOpen,
  FolderPlus,
  Gamepad2,
  Globe,
  Info,
  KeyRound,
  Monitor,
  Moon,
  Palette,
  Play,
  RefreshCw,
  RotateCcw,
  Settings,
  Sliders,
  Sun,
  Trash2,
  Undo2,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import {
  clearCoverCache,
  formatBytes,
  formatPlaytime,
  getCoverCacheStats,
  openGameFolder,
  pickDirectory,
  setSteamGridDbApiKey,
  sourceLabel,
} from "../api";
import {
  ACCENT_SWATCHES,
  DEFAULT_INTERFACE_SETTINGS,
  SURFACE_PRESETS,
  coverAspectToCss,
} from "../themeEngine";
import type {
  AppSettings,
  CoverAspect,
  CoverCacheStats,
  CoverSyncProgressPayload,
  Game,
  InterfaceSettings,
  SurfacePreset,
  ThemeMode,
} from "../types";
import { GameArtwork } from "./GameArtwork";

interface SettingsViewProps {
  settings: AppSettings;
  onUpdateSettings: (next: AppSettings, immediate?: boolean) => Promise<void>;
  onPreviewInterface: (nextInterface: InterfaceSettings) => void;
  onScanNow: () => Promise<void>;
  onFetchMissingCovers: (force?: boolean) => Promise<void>;
  scanning: boolean;
  coverSync: CoverSyncProgressPayload | null;
  lastScanAt: string | null;
  dataPath: string;
  games: Game[];
  initialSection?: SettingsSection;
  onNotify: (msg: string, isError?: boolean) => void;
}

export type SettingsSection = "general" | "interface" | "games" | "monitor" | "about";

function SwitchControl({
  checked,
  onChange,
  ariaLabel,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  ariaLabel: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      className={`nexus-switch ${checked ? "checked" : ""}`}
      onClick={() => onChange(!checked)}
    >
      <span className="nexus-switch-thumb" />
    </button>
  );
}

const COVER_ASPECT_OPTIONS: { id: CoverAspect; label: string; desc: string }[] = [
  { id: "2:3", label: "2:3 Retrato HD", desc: "Padrão 600×900 / 1000×1500" },
  { id: "3:4", label: "3:4 Clássico", desc: "Capa vertical compacta" },
  { id: "16:9", label: "16:9 Widescreen", desc: "Banner horizontal" },
  { id: "1:1", label: "1:1 Quadrado", desc: "Box art simétrica" },
];

export function SettingsView({
  settings,
  onUpdateSettings,
  onPreviewInterface,
  onScanNow,
  onFetchMissingCovers,
  scanning,
  coverSync,
  lastScanAt,
  dataPath,
  games,
  initialSection = "general",
  onNotify,
}: SettingsViewProps) {
  const [section, setSection] = useState<SettingsSection>(initialSection);
  const [manualDir, setManualDir] = useState("");
  const [saving, setSaving] = useState(false);
  const [cacheStats, setCacheStats] = useState<CoverCacheStats | null>(null);
  const [sgdbKeyInput, setSgdbKeyInput] = useState("");
  const [clearingCache, setClearingCache] = useState(false);

  // Snapshot of interface settings when entering Interface tab so the user can revert session tweaks cleanly
  const sessionBaselineRef = useRef<InterfaceSettings>(settings.interface);
  const debounceTimerRef = useRef<number | null>(null);

  useEffect(() => {
    setSection(initialSection);
  }, [initialSection]);

  useEffect(() => {
    if (section === "interface") {
      sessionBaselineRef.current = { ...settings.interface };
    }
    if (section === "games") {
      getCoverCacheStats()
        .then(setCacheStats)
        .catch(() => {});
    }
  }, [section]);

  useEffect(() => {
    return () => {
      if (debounceTimerRef.current) {
        window.clearTimeout(debounceTimerRef.current);
      }
    };
  }, []);

  const patch = async (partial: Partial<AppSettings>) => {
    setSaving(true);
    try {
      await onUpdateSettings({ ...settings, ...partial }, true);
    } finally {
      setSaving(false);
    }
  };

  /** Apply interface tweak instantaneously to UI and persist smoothly to disk. */
  const updateInterface = (partial: Partial<InterfaceSettings>, immediate = false) => {
    const nextInterface: InterfaceSettings = {
      ...settings.interface,
      ...partial,
    };
    const nextSettings: AppSettings = {
      ...settings,
      theme: nextInterface.theme_mode,
      interface: nextInterface,
    };

    // Instant visual feedback with 0ms delay across the entire app
    onPreviewInterface(nextInterface);

    if (debounceTimerRef.current) {
      window.clearTimeout(debounceTimerRef.current);
      debounceTimerRef.current = null;
    }

    if (immediate) {
      void onUpdateSettings(nextSettings, true);
    } else {
      debounceTimerRef.current = window.setTimeout(() => {
        void onUpdateSettings(nextSettings, true);
      }, 220);
    }
  };

  const handleRestoreInterfaceDefaults = async () => {
    updateInterface({ ...DEFAULT_INTERFACE_SETTINGS }, true);
    onNotify("Personalização da interface restaurada para o padrão Liquid Glass Azul.");
  };

  const handleRevertSession = async () => {
    updateInterface({ ...sessionBaselineRef.current }, true);
    onNotify("Alterações desta sessão revertidas.");
  };

  const hasInterfaceChangesFromDefault = useMemo(() => {
    const cur = settings.interface;
    const def = DEFAULT_INTERFACE_SETTINGS;
    return (
      cur.theme_mode !== def.theme_mode ||
      cur.accent_color.toLowerCase() !== def.accent_color.toLowerCase() ||
      cur.surface_preset !== def.surface_preset ||
      cur.custom_surface_color.toLowerCase() !== def.custom_surface_color.toLowerCase() ||
      Math.abs(cur.glass_opacity - def.glass_opacity) > 0.005 ||
      cur.glass_blur_px !== def.glass_blur_px ||
      cur.border_radius_px !== def.border_radius_px ||
      cur.font_scale_pct !== def.font_scale_pct ||
      cur.card_size_px !== def.card_size_px ||
      cur.cover_aspect !== def.cover_aspect
    );
  }, [settings.interface]);

  const previewGame = useMemo(() => {
    return games.find((g) => Boolean(g.cover_path)) ?? games[0] ?? null;
  }, [games]);

  const handleAddFolderBrowse = async () => {
    const picked = await pickDirectory();
    if (!picked) return;
    if (
      settings.custom_scan_dirs.some(
        (d) => d.toLowerCase() === picked.toLowerCase()
      )
    ) {
      return;
    }
    await patch({
      custom_scan_dirs: [...settings.custom_scan_dirs, picked],
    });
  };

  const handleAddFolderManual = async () => {
    const trimmed = manualDir.trim();
    if (!trimmed) return;
    if (
      !settings.custom_scan_dirs.some(
        (d) => d.toLowerCase() === trimmed.toLowerCase()
      )
    ) {
      await patch({
        custom_scan_dirs: [...settings.custom_scan_dirs, trimmed],
      });
    }
    setManualDir("");
  };

  const handleRemoveFolder = async (dir: string) => {
    await patch({
      custom_scan_dirs: settings.custom_scan_dirs.filter((d) => d !== dir),
    });
  };

  const handleClearCache = async () => {
    setClearingCache(true);
    try {
      const removed = await clearCoverCache();
      const freshStats = await getCoverCacheStats();
      setCacheStats(freshStats);
      onNotify(
        `Cache de capas limpo (${removed} arquivo(s) removido(s)). Capas manuais foram preservadas.`
      );
    } catch (err) {
      onNotify(`Erro ao limpar cache: ${String(err)}`, true);
    } finally {
      setClearingCache(false);
    }
  };

  const handleSaveSgdbKey = async () => {
    try {
      const hasKey = await setSteamGridDbApiKey(sgdbKeyInput);
      setSgdbKeyInput("");
      const freshStats = await getCoverCacheStats();
      setCacheStats(freshStats);
      onNotify(
        hasKey
          ? "Chave SteamGridDB salva localmente com segurança no backend Rust."
          : "Chave SteamGridDB removida."
      );
    } catch (err) {
      onNotify(`Erro ao salvar chave: ${String(err)}`, true);
    }
  };

  const runningGames = games.filter((g) => g.is_running);
  const iface = settings.interface;

  return (
    <div>
      <div className="view-header">
        <div className="view-title-group">
          <h1 className="view-title">
            <Settings size={23} />
            <span>Configurações</span>
          </h1>
          <p className="view-subtitle">
            Personalize tema Liquid Glass, cores, capas em alta resolução, bibliotecas e contador de horas
          </p>
        </div>
      </div>

      <div className="settings-layout">
        <nav className="settings-nav" aria-label="Categorias de configurações">
          <button
            type="button"
            className={`settings-nav-btn ${section === "general" ? "active" : ""}`}
            onClick={() => setSection("general")}
          >
            <Sliders size={16} />
            <span>Geral</span>
          </button>
          <button
            type="button"
            className={`settings-nav-btn ${section === "interface" ? "active" : ""}`}
            onClick={() => setSection("interface")}
          >
            <Palette size={16} />
            <span>Interface</span>
          </button>
          <button
            type="button"
            className={`settings-nav-btn ${section === "games" ? "active" : ""}`}
            onClick={() => setSection("games")}
          >
            <Gamepad2 size={16} />
            <span>Jogos e Capas</span>
          </button>
          <button
            type="button"
            className={`settings-nav-btn ${section === "monitor" ? "active" : ""}`}
            onClick={() => setSection("monitor")}
          >
            <Activity size={16} />
            <span>Monitoramento</span>
          </button>
          <button
            type="button"
            className={`settings-nav-btn ${section === "about" ? "active" : ""}`}
            onClick={() => setSection("about")}
          >
            <Info size={16} />
            <span>Sobre</span>
          </button>
        </nav>

        <section className="settings-panel" aria-live="polite">
          {section === "general" && (
            <>
              <h2 className="settings-section-title">Geral</h2>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Iniciar com o Windows</strong>
                  <span>
                    Registra o Nexus Game Hub na inicialização do usuário (HKCU\...\Run) para
                    monitorar horas desde o boot.
                  </span>
                </div>
                <SwitchControl
                  checked={settings.start_with_windows}
                  onChange={(v) => patch({ start_with_windows: v })}
                  ariaLabel="Iniciar com o Windows"
                />
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Minimizar para a bandeja</strong>
                  <span>
                    Ao clicar no botão fechar, mantém o Nexus rodando na bandeja do Windows para
                    continuar contando o tempo de jogo.
                  </span>
                </div>
                <SwitchControl
                  checked={settings.minimize_to_tray}
                  onChange={(v) => patch({ minimize_to_tray: v })}
                  ariaLabel="Minimizar para a bandeja"
                />
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Detectar jogos automaticamente</strong>
                  <span>
                    Escaneia Steam, Xbox, Epic, GOG, Ubisoft, Rockstar e pastas locais ao abrir o
                    Nexus Game Hub.
                  </span>
                </div>
                <SwitchControl
                  checked={settings.auto_scan_on_startup}
                  onChange={(v) => patch({ auto_scan_on_startup: v })}
                  ariaLabel="Detectar jogos automaticamente"
                />
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Idioma</strong>
                  <span>Idioma da interface do aplicativo.</span>
                </div>
                <select
                  className="glass-select"
                  value={settings.language}
                  onChange={(e) => patch({ language: e.target.value })}
                  aria-label="Idioma"
                >
                  <option value="pt-BR">Português (Brasil)</option>
                </select>
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Modo de Tema</strong>
                  <span>
                    Alterne entre escuro, claro ou automático acompanhando o tema do Windows.
                  </span>
                </div>
                <select
                  className="glass-select"
                  value={iface.theme_mode}
                  onChange={(e) =>
                    updateInterface({ theme_mode: e.target.value as ThemeMode }, true)
                  }
                  aria-label="Modo de tema visual"
                >
                  <option value="dark">Escuro (Liquid Glass)</option>
                  <option value="light">Claro (Liquid Glass)</option>
                  <option value="auto">Automático (Sistema Windows)</option>
                </select>
              </div>
            </>
          )}

          {section === "interface" && (
            <div className="interface-studio">
              <div className="studio-header-row">
                <div>
                  <h2 className="settings-section-title">Personalização Liquid Glass</h2>
                  <p className="studio-desc">
                    Todas as alterações são aplicadas instantaneamente em todas as abas e salvas
                    automaticamente no seu PC.
                  </p>
                </div>

                <div className="studio-header-actions">
                  <button
                    type="button"
                    className="glass-btn"
                    onClick={handleRevertSession}
                    title="Desfazer alterações feitas desde que você abriu este painel"
                  >
                    <Undo2 size={14} />
                    <span>Reverter</span>
                  </button>
                  <button
                    type="button"
                    className="glass-btn"
                    onClick={handleRestoreInterfaceDefaults}
                    disabled={!hasInterfaceChangesFromDefault}
                    title="Restaurar estilo Liquid Glass Azul padrão"
                  >
                    <RotateCcw size={14} />
                    <span>Restaurar Padrões</span>
                  </button>
                </div>
              </div>

              {/* Live Visual Preview Stage */}
              <div className="studio-preview-box" aria-label="Pré-visualização em tempo real">
                <div className="studio-preview-card-wrap">
                  <div
                    className="studio-preview-game-card"
                    style={{
                      width: `${Math.min(200, Math.max(132, Math.round(iface.card_size_px * 0.84)))}px`,
                    }}
                  >
                    <div
                      className="studio-preview-poster"
                      style={{ aspectRatio: coverAspectToCss(iface.cover_aspect) }}
                    >
                      {previewGame ? (
                        <GameArtwork game={previewGame} variant="cover" />
                      ) : (
                        <div className="artwork-fallback">
                          <div className="artwork-monogram">NX</div>
                        </div>
                      )}
                    </div>
                    <div className="game-card-body">
                      <h4 className="game-card-title">
                        {previewGame?.title ?? "Pré-visualização"}
                      </h4>
                      <div className="game-card-sub">
                        <span>
                          {previewGame ? formatPlaytime(previewGame.playtime_seconds) : "0 min"}
                        </span>
                        <span>{previewGame ? sourceLabel(previewGame.source) : "Nexus"}</span>
                      </div>
                    </div>
                  </div>
                </div>

                <div className="studio-preview-controls">
                  <div className="studio-preview-heading">Pré-visualização Instantânea</div>
                  <p className="studio-preview-caption">
                    Modo <strong>{iface.theme_mode === "auto" ? "Automático" : iface.theme_mode === "dark" ? "Escuro" : "Claro"}</strong> •
                    Proporção <strong>{iface.cover_aspect}</strong> •
                    Fonte <strong>{iface.font_scale_pct}%</strong> •
                    Cartão <strong>{iface.card_size_px}px</strong>
                  </p>
                  <div className="studio-preview-btns">
                    <button type="button" className="primary-btn primary-btn-sm" tabIndex={-1}>
                      <Play size={13} fill="currentColor" />
                      <span>Botão Primário</span>
                    </button>
                    <button type="button" className="glass-btn" tabIndex={-1}>
                      Vidro {Math.round(iface.glass_opacity * 100)}% • {iface.glass_blur_px}px blur
                    </button>
                  </div>
                  <div className="disk-bar-track" style={{ maxWidth: "260px" }}>
                    <div className="disk-bar-fill" style={{ transform: "scaleX(0.68)" }} />
                  </div>
                </div>
              </div>

              {/* 1. Theme Mode Selector (Dark / Light / Auto) */}
              <div className="studio-group">
                <div className="studio-group-label">
                  <strong>Modo de Aparência</strong>
                  <span>Escolha entre modo escuro, claro ou sincronizado com o Windows.</span>
                </div>
                <div className="mode-cards">
                  {(
                    [
                      {
                        id: "dark" as ThemeMode,
                        label: "Escuro",
                        sub: "Vidro oceânico noturno",
                        icon: Moon,
                      },
                      {
                        id: "light" as ThemeMode,
                        label: "Claro",
                        sub: "Vidro glaciar luminoso",
                        icon: Sun,
                      },
                      {
                        id: "auto" as ThemeMode,
                        label: "Automático",
                        sub: "Segue o tema do Windows",
                        icon: Monitor,
                      },
                    ] as const
                  ).map(({ id, label, sub, icon: Icon }) => (
                    <button
                      key={id}
                      type="button"
                      className={`mode-card ${iface.theme_mode === id ? "active" : ""}`}
                      onClick={() => updateInterface({ theme_mode: id }, true)}
                    >
                      <Icon size={18} />
                      <div>
                        <strong>{label}</strong>
                        <span>{sub}</span>
                      </div>
                    </button>
                  ))}
                </div>
              </div>

              {/* 2. Interface Surface & Glass Palette */}
              <div className="studio-group">
                <div className="studio-group-label">
                  <strong>Cores da Interface (Superfície Liquid Glass)</strong>
                  <span>Define a tonalidade atmosférica de fundo e dos painéis translúcidos.</span>
                </div>
                <div className="surface-preset-grid">
                  {SURFACE_PRESETS.map((preset) => (
                    <button
                      key={preset.id}
                      type="button"
                      className={`surface-preset-card ${
                        iface.surface_preset === preset.id ? "active" : ""
                      }`}
                      onClick={() =>
                        updateInterface({ surface_preset: preset.id as SurfacePreset }, true)
                      }
                    >
                      <span
                        className="surface-swatch-dot"
                        style={{
                          background: `linear-gradient(135deg, rgb(${preset.darkSurface.join(",")}), ${preset.ambientDark[0]})`,
                        }}
                      />
                      <div>
                        <strong>{preset.name}</strong>
                        <span>{preset.description}</span>
                      </div>
                    </button>
                  ))}

                  <div
                    className={`surface-preset-card custom-surface-tile ${
                      iface.surface_preset === "custom" ? "active" : ""
                    }`}
                  >
                    <input
                      type="color"
                      className="color-picker-input"
                      value={iface.custom_surface_color}
                      aria-label="Escolher cor personalizada da interface"
                      onChange={(e) =>
                        updateInterface({
                          surface_preset: "custom",
                          custom_surface_color: e.target.value,
                        })
                      }
                    />
                    <div
                      style={{ cursor: "pointer" }}
                      onClick={() => updateInterface({ surface_preset: "custom" }, true)}
                    >
                      <strong>Personalizado</strong>
                      <span>{iface.custom_surface_color.toUpperCase()}</span>
                    </div>
                  </div>
                </div>
              </div>

              {/* 3. Accent Color Picker */}
              <div className="studio-group">
                <div className="studio-group-label">
                  <strong>Cor de Destaque</strong>
                  <span>
                    Aplicada em botões principais, aba ativa, filtros e barras de armazenamento com
                    contraste automático.
                  </span>
                </div>
                <div className="accent-swatch-row">
                  {ACCENT_SWATCHES.map((sw) => {
                    const selected =
                      iface.accent_color.toLowerCase() === sw.hex.toLowerCase();
                    return (
                      <button
                        key={sw.id}
                        type="button"
                        className={`accent-swatch-btn ${selected ? "active" : ""}`}
                        style={{ backgroundColor: sw.hex }}
                        title={`${sw.name} (${sw.hex})`}
                        aria-label={`Cor de destaque ${sw.name}`}
                        onClick={() => updateInterface({ accent_color: sw.hex }, true)}
                      >
                        {selected && <Check size={14} color="#ffffff" strokeWidth={2.6} />}
                      </button>
                    );
                  })}

                  <label className="custom-accent-picker" title="Escolher qualquer cor de destaque">
                    <input
                      type="color"
                      className="color-picker-input"
                      value={iface.accent_color}
                      onChange={(e) => updateInterface({ accent_color: e.target.value })}
                    />
                    <span>{iface.accent_color.toUpperCase()}</span>
                  </label>
                </div>
              </div>

              {/* 4. Transparency, Blur, Radius, Font Scale & Card Size Sliders */}
              <div className="studio-sliders-grid">
                <div className="slider-control">
                  <div className="slider-header">
                    <label htmlFor="slider-opacity">Opacidade dos painéis de vidro</label>
                    <span className="slider-value">{Math.round(iface.glass_opacity * 100)}%</span>
                  </div>
                  <input
                    id="slider-opacity"
                    type="range"
                    min={25}
                    max={90}
                    step={1}
                    value={Math.round(iface.glass_opacity * 100)}
                    onChange={(e) =>
                      updateInterface({ glass_opacity: Number(e.target.value) / 100 })
                    }
                  />
                </div>

                <div className="slider-control">
                  <div className="slider-header">
                    <label htmlFor="slider-blur">Intensidade do desfoque (Blur)</label>
                    <span className="slider-value">{iface.glass_blur_px} px</span>
                  </div>
                  <input
                    id="slider-blur"
                    type="range"
                    min={6}
                    max={32}
                    step={1}
                    value={iface.glass_blur_px}
                    onChange={(e) =>
                      updateInterface({ glass_blur_px: Number(e.target.value) })
                    }
                  />
                </div>

                <div className="slider-control">
                  <div className="slider-header">
                    <label htmlFor="slider-radius">Arredondamento dos elementos</label>
                    <span className="slider-value">{iface.border_radius_px} px</span>
                  </div>
                  <input
                    id="slider-radius"
                    type="range"
                    min={4}
                    max={24}
                    step={1}
                    value={iface.border_radius_px}
                    onChange={(e) =>
                      updateInterface({ border_radius_px: Number(e.target.value) })
                    }
                  />
                </div>

                <div className="slider-control">
                  <div className="slider-header">
                    <label htmlFor="slider-font">Tamanho das fontes</label>
                    <span className="slider-value">{iface.font_scale_pct}%</span>
                  </div>
                  <input
                    id="slider-font"
                    type="range"
                    min={85}
                    max={120}
                    step={1}
                    value={iface.font_scale_pct}
                    onChange={(e) =>
                      updateInterface({ font_scale_pct: Number(e.target.value) })
                    }
                  />
                </div>

                <div className="slider-control" style={{ gridColumn: "1 / -1" }}>
                  <div className="slider-header">
                    <label htmlFor="slider-card-size">Tamanho dos cartões na Biblioteca e Favoritos</label>
                    <span className="slider-value">{iface.card_size_px} px</span>
                  </div>
                  <input
                    id="slider-card-size"
                    type="range"
                    min={145}
                    max={240}
                    step={2}
                    value={iface.card_size_px}
                    onChange={(e) =>
                      updateInterface({ card_size_px: Number(e.target.value) })
                    }
                  />
                </div>
              </div>

              {/* 5. Cover Aspect / Dimensions */}
              <div className="studio-group">
                <div className="studio-group-label">
                  <strong>Dimensões e Proporção das Capas</strong>
                  <span>
                    As capas são enquadradas sem distorção (<code>object-fit: cover</code>). Padrão
                    recomendado: 2:3 (600×900 / 1000×1500).
                  </span>
                </div>
                <div className="aspect-cards">
                  {COVER_ASPECT_OPTIONS.map((opt) => (
                    <button
                      key={opt.id}
                      type="button"
                      className={`aspect-card ${iface.cover_aspect === opt.id ? "active" : ""}`}
                      onClick={() => updateInterface({ cover_aspect: opt.id }, true)}
                    >
                      <strong>{opt.label}</strong>
                      <span>{opt.desc}</span>
                    </button>
                  ))}
                </div>
              </div>
            </div>
          )}

          {section === "games" && (
            <>
              <h2 className="settings-section-title">Jogos, Scanner e Capas em Alta Resolução</h2>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Buscar capas de alta resolução automaticamente</strong>
                  <span>
                    Consulta APIs oficiais (Steam Store CDN 2x 1200×1800, Microsoft Store DisplayCatalog
                    1440×2160 e SteamGridDB opcional) com validação mínima de 600×900 px e cache local.
                  </span>
                </div>
                <SwitchControl
                  checked={settings.auto_fetch_covers}
                  onChange={(v) => patch({ auto_fetch_covers: v })}
                  ariaLabel="Buscar capas de alta resolução automaticamente"
                />
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Atualizar capas da biblioteca agora</strong>
                  <span>
                    {coverSync?.in_progress
                      ? `Sincronizando capas: ${coverSync.completed} de ${coverSync.total} (${coverSync.updated} atualizada(s))...`
                      : cacheStats
                        ? `Cache local: ${cacheStats.cached_files} imagem(ns) (${formatBytes(cacheStats.total_bytes)}) em ${cacheStats.cache_dir}`
                        : "Baixa capas faltantes ou atualiza capas pequenas para alta resolução."}
                  </span>
                </div>
                <div style={{ display: "flex", gap: "8px", flexShrink: 0 }}>
                  <button
                    type="button"
                    className="glass-btn"
                    onClick={handleClearCache}
                    disabled={clearingCache}
                    title="Limpar cache automático (mantém capas substituídas manualmente)"
                  >
                    <Trash2 size={14} />
                    <span>Limpar Cache</span>
                  </button>
                  <button
                    type="button"
                    className="primary-btn primary-btn-sm"
                    onClick={() => onFetchMissingCovers(true)}
                    disabled={Boolean(coverSync?.in_progress)}
                  >
                    <Globe size={14} className={coverSync?.in_progress ? "spin" : ""} />
                    <span>{coverSync?.in_progress ? "Buscando..." : "Buscar Capas"}</span>
                  </button>
                </div>
              </div>

              <div className="setting-row" style={{ flexDirection: "column", alignItems: "stretch" }}>
                <div className="setting-label">
                  <strong>Chave de API SteamGridDB (Opcional)</strong>
                  <span>
                    Fonte complementar opcional para capas personalizadas. A chave é armazenada
                    exclusivamente no backend Rust local (nunca exposta ao frontend).{" "}
                    {cacheStats?.has_steamgriddb_key
                      ? "Status: chave configurada."
                      : "Status: usando Steam CDN + Microsoft Store (sem necessidade de chave)."}
                  </span>
                </div>
                <div className="form-input-row" style={{ marginTop: "8px" }}>
                  <input
                    type="password"
                    className="text-input"
                    placeholder={
                      cacheStats?.has_steamgriddb_key
                        ? "Digite uma nova chave ou deixe vazio e salve para remover"
                        : "Cole sua chave pessoal da API SteamGridDB (opcional)"
                    }
                    value={sgdbKeyInput}
                    onChange={(e) => setSgdbKeyInput(e.target.value)}
                  />
                  <button type="button" className="glass-btn" onClick={handleSaveSgdbKey}>
                    <KeyRound size={14} />
                    <span>Salvar Chave</span>
                  </button>
                </div>
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Ocultar ferramentas e trilhas sonoras da Steam</strong>
                  <span>
                    Filtra redistribuíveis, ferramentas (como Blender/Godot) e OSTs para manter
                    apenas jogos jogáveis.
                  </span>
                </div>
                <SwitchControl
                  checked={settings.hide_tools_and_soundtracks}
                  onChange={async (v) => {
                    await patch({ hide_tools_and_soundtracks: v });
                    await onScanNow();
                  }}
                  ariaLabel="Ocultar ferramentas e trilhas sonoras"
                />
              </div>

              <div className="setting-row" style={{ flexDirection: "column", alignItems: "stretch" }}>
                <div
                  style={{
                    display: "flex",
                    justifyContent: "space-between",
                    alignItems: "center",
                    gap: "12px",
                  }}
                >
                  <div className="setting-label">
                    <strong>Pastas personalizadas de jogos</strong>
                    <span>
                      Além de Steam, XboxGames, Epic, GOG, Ubisoft, Rockstar e pastas padrão
                      (Jogos / Games), adicione diretórios extras para escanear.
                    </span>
                  </div>
                  <button
                    type="button"
                    className="glass-btn"
                    onClick={handleAddFolderBrowse}
                  >
                    <FolderPlus size={15} />
                    <span>Escolher Pasta</span>
                  </button>
                </div>

                <div className="form-input-row" style={{ marginTop: "8px" }}>
                  <input
                    type="text"
                    className="text-input"
                    placeholder="Ex.: H:\GTAVEnhanced ou D:\MeusJogos"
                    value={manualDir}
                    onChange={(e) => setManualDir(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") handleAddFolderManual();
                    }}
                  />
                  <button
                    type="button"
                    className="glass-btn"
                    onClick={handleAddFolderManual}
                    disabled={!manualDir.trim() || saving}
                  >
                    Adicionar
                  </button>
                </div>

                {settings.custom_scan_dirs.length > 0 && (
                  <div className="folder-list" style={{ marginTop: "10px" }}>
                    {settings.custom_scan_dirs.map((dir) => (
                      <div key={dir} className="folder-item">
                        <span style={{ wordBreak: "break-all" }}>{dir}</span>
                        <button
                          type="button"
                          className="icon-btn-subtle"
                          onClick={() => handleRemoveFolder(dir)}
                          title="Remover pasta"
                          aria-label={`Remover ${dir}`}
                        >
                          <Trash2 size={14} />
                        </button>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Executar varredura completa agora</strong>
                  <span>
                    {lastScanAt
                      ? `Última varredura: ${new Date(lastScanAt).toLocaleString("pt-BR")}`
                      : "Nenhuma varredura concluída ainda."}
                  </span>
                </div>
                <button
                  type="button"
                  className="primary-btn primary-btn-sm"
                  onClick={onScanNow}
                  disabled={scanning}
                >
                  <RefreshCw size={14} className={scanning ? "spin" : ""} />
                  <span>{scanning ? "Escaneando..." : "Escanear Agora"}</span>
                </button>
              </div>
            </>
          )}

          {section === "monitor" && (
            <>
              <h2 className="settings-section-title">Contador de Horas em Segundo Plano</h2>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Status do monitor de processos</strong>
                  <span>
                    Ativo continuamente em thread Rust nativa. Detecta e contabiliza horas mesmo
                    quando você abre o jogo diretamente pelo Steam, Área de Trabalho ou Explorer.
                  </span>
                </div>
                <span
                  className="source-chip"
                  style={{
                    background: "var(--live-bg)",
                    color: "var(--live-text)",
                    border: "1px solid var(--live-border)",
                    padding: "5px 11px",
                  }}
                >
                  Monitorando {games.length} {games.length === 1 ? "jogo" : "jogos"}
                </span>
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Intervalo de verificação de processos</strong>
                  <span>
                    Define a cada quantos segundos o Nexus verifica os processos ativos do Windows.
                  </span>
                </div>
                <select
                  className="glass-select"
                  value={settings.process_poll_interval_secs}
                  onChange={(e) =>
                    patch({ process_poll_interval_secs: Number(e.target.value) })
                  }
                  aria-label="Intervalo de verificação"
                >
                  <option value={1}>1 segundo (Instantâneo)</option>
                  <option value={2}>2 segundos (Recomendado)</option>
                  <option value={3}>3 segundos</option>
                  <option value={5}>5 segundos</option>
                  <option value={10}>10 segundos (Econômico)</option>
                </select>
              </div>

              <div className="setting-row">
                <div className="setting-label">
                  <strong>Sessões ativas agora</strong>
                  <span>
                    {runningGames.length > 0
                      ? runningGames.map((g) => `${g.title} (${g.executable_name})`).join(", ")
                      : "Nenhum jogo monitorado está em execução neste instante."}
                  </span>
                </div>
              </div>
            </>
          )}

          {section === "about" && (
            <>
              <h2 className="settings-section-title">Sobre o Nexus Game Hub</h2>

              <div className="meta-grid">
                <div className="meta-box">
                  <span>Versão</span>
                  <strong>1.1.0 (Windows x64)</strong>
                </div>
                <div className="meta-box">
                  <span>Motor Nativo</span>
                  <strong>Rust + Tauri v2</strong>
                </div>
                <div className="meta-box">
                  <span>Interface</span>
                  <strong>Liquid Glass Personalizável</strong>
                </div>
                <div className="meta-box">
                  <span>Jogos Monitorados</span>
                  <strong>{games.length} reais locais</strong>
                </div>
              </div>

              <div className="form-field">
                <label>Banco de dados local (persistência atômica JSON)</label>
                <div className="code-path">{dataPath || "%APPDATA%\\NexusGameHub\\library.json"}</div>
              </div>

              <div>
                <button
                  type="button"
                  className="glass-btn"
                  onClick={() => {
                    if (dataPath) openGameFolder(dataPath).catch(() => {});
                  }}
                >
                  <FolderOpen size={15} />
                  <span>Abrir pasta de dados</span>
                </button>
              </div>
            </>
          )}
        </section>
      </div>
    </div>
  );
}
