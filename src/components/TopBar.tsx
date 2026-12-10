import {
  Activity,
  Copy,
  Minus,
  Monitor,
  Moon,
  Plus,
  RefreshCw,
  Search,
  Square,
  Sun,
  X,
} from "lucide-react";
import { useState } from "react";
import { windowControls } from "../api";
import type { CoverSyncProgressPayload, Game, ThemeMode } from "../types";

interface TopBarProps {
  searchQuery: string;
  onSearchChange: (q: string) => void;
  themeMode: ThemeMode;
  effectiveTheme: "dark" | "light";
  onCycleThemeMode: () => void;
  onOpenAddModal: () => void;
  onScanNow: () => void;
  scanning: boolean;
  coverSync: CoverSyncProgressPayload | null;
  isMaximized: boolean;
  onMaximizedChange: (max: boolean) => void;
  runningGames: Game[];
  lastScanAt: string | null;
}

export function TopBar({
  searchQuery,
  onSearchChange,
  themeMode,
  effectiveTheme,
  onCycleThemeMode,
  onOpenAddModal,
  onScanNow,
  scanning,
  coverSync,
  isMaximized,
  onMaximizedChange,
  runningGames,
  lastScanAt,
}: TopBarProps) {
  const [activityOpen, setActivityOpen] = useState(false);

  const handleToggleMax = async () => {
    const next = await windowControls.toggleMaximize();
    onMaximizedChange(next);
  };

  return (
    <header
      className="nexus-topbar"
      data-tauri-drag-region
      onDoubleClick={(e) => {
        if ((e.target as HTMLElement).closest("button, input, select")) return;
        handleToggleMax();
      }}
    >
      <div className="search-box">
        <Search size={16} className="search-icon" />
        <input
          type="text"
          className="search-input"
          placeholder="Buscar jogos instalados ou adicionados..."
          value={searchQuery}
          onChange={(e) => onSearchChange(e.target.value)}
          aria-label="Buscar jogos"
        />
        {searchQuery && (
          <button
            type="button"
            className="search-clear"
            onClick={() => onSearchChange("")}
            aria-label="Limpar busca"
          >
            <X size={12} />
          </button>
        )}
      </div>

      <div className="topbar-right">
        {coverSync?.in_progress && (
          <span
            className="cover-sync-badge"
            title="Baixando capas de alta resolução em segundo plano"
          >
            <RefreshCw size={12} className="spin" />
            <span>
              Capas {coverSync.completed}/{coverSync.total}
            </span>
          </span>
        )}

        <button
          type="button"
          className="glass-btn"
          onClick={onOpenAddModal}
          title="Adicionar jogo manualmente via arquivo .exe"
        >
          <Plus size={15} />
          <span>Adicionar .exe</span>
        </button>

        <button
          type="button"
          className="glass-btn"
          onClick={onScanNow}
          disabled={scanning}
          title="Escanear Steam, Xbox, Epic, GOG, Ubisoft e pastas locais"
        >
          <RefreshCw size={14} className={scanning ? "spin" : ""} />
          <span>{scanning ? "Escaneando..." : "Escanear PC"}</span>
        </button>

        <button
          type="button"
          className="glass-btn glass-btn-icon"
          onClick={onCycleThemeMode}
          title={
            themeMode === "auto"
              ? `Tema: Automático (Sistema atual: ${effectiveTheme === "dark" ? "Escuro" : "Claro"}) — clique para alternar`
              : themeMode === "dark"
                ? "Tema: Escuro — clique para mudar para Claro"
                : "Tema: Claro — clique para mudar para Automático"
          }
          aria-label="Alternar modo de tema (Escuro, Claro, Automático)"
        >
          {themeMode === "auto" ? (
            <Monitor size={16} />
          ) : themeMode === "dark" ? (
            <Sun size={16} />
          ) : (
            <Moon size={16} />
          )}
        </button>

        <div style={{ position: "relative" }}>
          <button
            type="button"
            className="glass-btn glass-btn-icon"
            onClick={() => setActivityOpen((prev) => !prev)}
            title="Status do monitor de horas e scanner"
            aria-label="Atividade do monitor"
            style={
              runningGames.length > 0
                ? { borderColor: "var(--live-border)", color: "var(--live-text)" }
                : undefined
            }
          >
            <Activity size={16} />
          </button>

          {activityOpen && (
            <div
              className="floating-menu"
              style={{
                top: "56px",
                right: "118px",
                width: "290px",
                padding: "12px",
              }}
            >
              <div
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "center",
                  marginBottom: "8px",
                }}
              >
                <strong style={{ fontSize: "0.85rem" }}>Monitor em Segundo Plano</strong>
                <button
                  type="button"
                  className="icon-btn-subtle"
                  onClick={() => setActivityOpen(false)}
                  aria-label="Fechar painel"
                >
                  <X size={13} />
                </button>
              </div>
              <div style={{ fontSize: "0.78rem", color: "var(--text-secondary)", lineHeight: 1.45 }}>
                {runningGames.length > 0 ? (
                  <div>
                    <div style={{ color: "var(--live-text)", fontWeight: 600, marginBottom: 4 }}>
                      Contando tempo em tempo real:
                    </div>
                    {runningGames.map((g) => (
                      <div key={g.id} style={{ padding: "3px 0" }}>
                        • {g.title}
                      </div>
                    ))}
                  </div>
                ) : (
                  <div>
                    Nenhum jogo aberto no momento. Quando qualquer jogo da biblioteca iniciar
                    (mesmo fora do Nexus), o tempo será contado automaticamente.
                  </div>
                )}
                {lastScanAt && (
                  <div style={{ marginTop: 8, color: "var(--text-muted)", fontSize: "0.73rem" }}>
                    Último scan:{" "}
                    {new Date(lastScanAt).toLocaleString("pt-BR", {
                      dateStyle: "short",
                      timeStyle: "short",
                    })}
                  </div>
                )}
              </div>
            </div>
          )}
        </div>

        <div className="window-controls">
          <button
            type="button"
            className="win-btn"
            onClick={() => windowControls.minimize()}
            aria-label="Minimizar janela"
            title="Minimizar"
          >
            <Minus size={14} />
          </button>
          <button
            type="button"
            className="win-btn"
            onClick={handleToggleMax}
            aria-label={isMaximized ? "Restaurar janela" : "Maximizar janela"}
            title={isMaximized ? "Restaurar" : "Maximizar"}
          >
            {isMaximized ? <Copy size={12} /> : <Square size={12} />}
          </button>
          <button
            type="button"
            className="win-btn close"
            onClick={() => windowControls.close()}
            aria-label="Fechar janela"
            title="Fechar"
          >
            <X size={15} />
          </button>
        </div>
      </div>
    </header>
  );
}
