import {
  Download,
  FolderOpen,
  MoreHorizontal,
  Pencil,
  Play,
  Search,
  Star,
  Trash2,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import {
  formatBytes,
  formatPlaytime,
  formatSessionClock,
  sourceLabel,
} from "../api";
import type { Game } from "../types";
import { GameArtwork } from "./GameArtwork";

interface InstalledViewProps {
  games: Game[];
  globalSearch: string;
  onPlayGame: (game: Game) => void;
  onSelectGame: (game: Game) => void;
  onToggleFavorite: (game: Game) => void;
  onOpenFolder: (game: Game) => void;
  onRemoveGame: (game: Game) => void;
}

interface FloatingMenuState {
  game: Game;
  x: number;
  y: number;
}

export function InstalledView({
  games,
  globalSearch,
  onPlayGame,
  onSelectGame,
  onToggleFavorite,
  onOpenFolder,
  onRemoveGame,
}: InstalledViewProps) {
  const [localFilter, setLocalFilter] = useState("");
  const [menu, setMenu] = useState<FloatingMenuState | null>(null);

  useEffect(() => {
    if (!menu) return;
    const close = () => setMenu(null);
    window.addEventListener("click", close);
    window.addEventListener("scroll", close, true);
    return () => {
      window.removeEventListener("click", close);
      window.removeEventListener("scroll", close, true);
    };
  }, [menu]);

  const installedGames = useMemo(() => {
    const q = (localFilter || globalSearch).trim().toLowerCase();
    return games
      .filter((g) => g.is_installed)
      .filter((g) => {
        if (!q) return true;
        return (
          g.title.toLowerCase().includes(q) ||
          g.executable_name.toLowerCase().includes(q) ||
          (g.drive_letter ?? "").toLowerCase().includes(q) ||
          sourceLabel(g.source).toLowerCase().includes(q)
        );
      })
      .sort((a, b) => {
        if (a.is_running !== b.is_running) return a.is_running ? -1 : 1;
        return b.size_bytes - a.size_bytes;
      });
  }, [games, localFilter, globalSearch]);

  const totalInstalledBytes = installedGames.reduce((sum, g) => sum + g.size_bytes, 0);

  return (
    <div>
      <div className="view-header">
        <div className="view-title-group">
          <h1 className="view-title">
            <Download size={23} />
            <span>Instalados</span>
          </h1>
          <p className="view-subtitle">
            Jogos instalados no seu PC ({installedGames.length}) •{" "}
            {formatBytes(totalInstalledBytes)} ocupados
          </p>
        </div>

        <div className="search-box" style={{ width: "260px" }}>
          <Search size={15} className="search-icon" />
          <input
            type="text"
            className="search-input"
            style={{ height: "34px" }}
            placeholder="Filtrar instalados..."
            value={localFilter}
            onChange={(e) => setLocalFilter(e.target.value)}
            aria-label="Filtrar jogos instalados"
          />
        </div>
      </div>

      {installedGames.length === 0 ? (
        <div className="empty-state">
          <h3>Nenhum jogo instalado encontrado</h3>
          <p>
            Nenhum executável local corresponde ao filtro atual. Use "Escanear PC" ou adicione um
            jogo manualmente.
          </p>
        </div>
      ) : (
        <div className="installed-list">
          {installedGames.map((game) => (
            <div key={game.id} className="installed-row">
              <div
                className="installed-thumb"
                onClick={() => onSelectGame(game)}
                style={{ cursor: "pointer" }}
              >
                <GameArtwork game={game} variant="thumb" />
              </div>

              <div className="installed-meta">
                <div className="installed-title-line">
                  <span className="installed-title" onClick={() => onSelectGame(game)}>
                    {game.title}
                  </span>
                  {game.is_running && (
                    <span
                      className="source-chip"
                      style={{
                        background: "var(--live-bg)",
                        color: "var(--live-text)",
                        border: "1px solid var(--live-border)",
                      }}
                    >
                      Jogando • {formatSessionClock(game.current_session_seconds)}
                    </span>
                  )}
                  <span className="source-chip">{sourceLabel(game.source)}</span>
                  {game.drive_letter && (
                    <span className="source-chip">{game.drive_letter}</span>
                  )}
                </div>

                <div className="installed-details">
                  <span>{formatPlaytime(game.playtime_seconds)}</span>
                  <span>•</span>
                  <span>{formatBytes(game.size_bytes)}</span>
                  <span>•</span>
                  <span title={game.executable_path}>{game.executable_name}</span>
                </div>
              </div>

              <div className="installed-actions">
                <button
                  type="button"
                  className="primary-btn primary-btn-sm"
                  onClick={() => onPlayGame(game)}
                >
                  <Play size={14} fill="currentColor" />
                  <span>Jogar</span>
                </button>

                <button
                  type="button"
                  className="glass-btn glass-btn-icon"
                  aria-label={`Mais ações para ${game.title}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    const rect = e.currentTarget.getBoundingClientRect();
                    setMenu({
                      game,
                      x: Math.min(rect.right - 210, window.innerWidth - 224),
                      y: Math.min(rect.bottom + 6, window.innerHeight - 190),
                    });
                  }}
                >
                  <MoreHorizontal size={16} />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      {menu && (
        <div
          className="floating-menu"
          style={{ left: `${Math.max(12, menu.x)}px`, top: `${menu.y}px` }}
          onClick={(e) => e.stopPropagation()}
        >
          <button
            type="button"
            onClick={() => {
              onToggleFavorite(menu.game);
              setMenu(null);
            }}
          >
            <Star
              size={14}
              color={menu.game.is_favorite ? "var(--star-color)" : undefined}
              fill={menu.game.is_favorite ? "var(--star-color)" : "none"}
            />
            <span>
              {menu.game.is_favorite ? "Remover dos favoritos" : "Adicionar aos favoritos"}
            </span>
          </button>

          <button
            type="button"
            onClick={() => {
              onSelectGame(menu.game);
              setMenu(null);
            }}
          >
            <Pencil size={14} />
            <span>Detalhes e editar</span>
          </button>

          <button
            type="button"
            onClick={() => {
              onOpenFolder(menu.game);
              setMenu(null);
            }}
          >
            <FolderOpen size={14} />
            <span>Abrir pasta do jogo</span>
          </button>

          <button
            type="button"
            className="danger"
            onClick={() => {
              onRemoveGame(menu.game);
              setMenu(null);
            }}
          >
            <Trash2 size={14} />
            <span>Remover da biblioteca</span>
          </button>
        </div>
      )}
    </div>
  );
}
