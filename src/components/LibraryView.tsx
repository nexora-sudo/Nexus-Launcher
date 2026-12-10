import {
  Gamepad2,
  LayoutGrid,
  List,
  Play,
  Star,
} from "lucide-react";
import { useMemo, useState } from "react";
import {
  formatBytes,
  formatPlaytime,
  formatSessionClock,
  sourceLabel,
} from "../api";
import type { Game, SortKey } from "../types";
import { GameArtwork } from "./GameArtwork";

interface LibraryViewProps {
  games: Game[];
  searchQuery: string;
  onPlayGame: (game: Game) => void;
  onSelectGame: (game: Game) => void;
  onToggleFavorite: (game: Game) => void;
}

export function LibraryView({
  games,
  searchQuery,
  onPlayGame,
  onSelectGame,
  onToggleFavorite,
}: LibraryViewProps) {
  const [selectedCategory, setSelectedCategory] = useState<string>("all");
  const [sortKey, setSortKey] = useState<SortKey>("name");
  const [viewMode, setViewMode] = useState<"grid" | "list">("grid");

  const categories = useMemo(() => {
    const counts = new Map<string, number>();
    for (const g of games) {
      const cat = g.category || "Outros";
      counts.set(cat, (counts.get(cat) ?? 0) + 1);
    }
    return Array.from(counts.entries()).sort((a, b) => b[1] - a[1]);
  }, [games]);

  const filteredGames = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const list = games.filter((g) => {
      if (selectedCategory !== "all" && g.category !== selectedCategory) {
        return false;
      }
      if (!q) return true;
      return (
        g.title.toLowerCase().includes(q) ||
        g.category.toLowerCase().includes(q) ||
        sourceLabel(g.source).toLowerCase().includes(q) ||
        g.executable_name.toLowerCase().includes(q)
      );
    });

    return list.sort((a, b) => {
      switch (sortKey) {
        case "playtime":
          return b.playtime_seconds - a.playtime_seconds;
        case "recent":
          return (b.last_played ?? "").localeCompare(a.last_played ?? "");
        case "size":
          return b.size_bytes - a.size_bytes;
        case "name":
        default:
          return a.title.localeCompare(b.title, "pt-BR");
      }
    });
  }, [games, searchQuery, selectedCategory, sortKey]);

  return (
    <div>
      <div className="view-header">
        <div className="view-title-group">
          <h1 className="view-title">
            <Gamepad2 size={24} />
            <span>Biblioteca</span>
          </h1>
          <p className="view-subtitle">
            Todos os jogos detectados no PC e adicionados manualmente ({games.length})
          </p>
        </div>

        <div className="toolbar-controls">
          <select
            className="glass-select"
            value={sortKey}
            onChange={(e) => setSortKey(e.target.value as SortKey)}
            aria-label="Ordenar biblioteca"
          >
            <option value="name">Ordenar por: Nome</option>
            <option value="playtime">Ordenar por: Tempo de Jogo</option>
            <option value="recent">Ordenar por: Recentes</option>
            <option value="size">Ordenar por: Tamanho</option>
          </select>

          <div className="segmented-toggle" role="group" aria-label="Modo de visualização">
            <button
              type="button"
              className={viewMode === "grid" ? "active" : ""}
              onClick={() => setViewMode("grid")}
              title="Visualização em grade"
              aria-label="Grade"
            >
              <LayoutGrid size={15} />
            </button>
            <button
              type="button"
              className={viewMode === "list" ? "active" : ""}
              onClick={() => setViewMode("list")}
              title="Visualização em lista"
              aria-label="Lista"
            >
              <List size={15} />
            </button>
          </div>
        </div>
      </div>

      <div className="filter-pills" role="tablist" aria-label="Filtrar por categoria">
        <button
          type="button"
          className={`filter-pill ${selectedCategory === "all" ? "active" : ""}`}
          onClick={() => setSelectedCategory("all")}
        >
          Todos ({games.length})
        </button>
        {categories.map(([cat, count]) => (
          <button
            key={cat}
            type="button"
            className={`filter-pill ${selectedCategory === cat ? "active" : ""}`}
            onClick={() => setSelectedCategory(cat)}
          >
            {cat} ({count})
          </button>
        ))}
      </div>

      {filteredGames.length === 0 ? (
        <div className="empty-state">
          <h3>Nenhum jogo encontrado para este filtro</h3>
          <p>
            Ajuste o termo de busca, selecione outra categoria ou adicione um executável (.exe)
            manualmente à sua biblioteca.
          </p>
        </div>
      ) : viewMode === "grid" ? (
        <div className="library-grid">
          {filteredGames.map((game) => (
            <article
              key={game.id}
              className="game-card"
              onClick={() => onSelectGame(game)}
            >
              <div className="game-card-poster">
                <GameArtwork game={game} variant="cover" />
                {game.is_running && (
                  <span className="card-running-pill">
                    <span className="pulse-dot" style={{ background: "#34d399" }} />
                    {formatSessionClock(game.current_session_seconds)}
                  </span>
                )}
                <button
                  type="button"
                  className={`card-fav-btn ${game.is_favorite ? "is-fav" : ""}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    onToggleFavorite(game);
                  }}
                  aria-label={
                    game.is_favorite
                      ? `Remover ${game.title} dos favoritos`
                      : `Favoritar ${game.title}`
                  }
                >
                  <Star size={14} fill={game.is_favorite ? "currentColor" : "none"} />
                </button>

                <div className="game-card-overlay">
                  <button
                    type="button"
                    className="primary-btn primary-btn-sm"
                    style={{ width: "100%" }}
                    onClick={(e) => {
                      e.stopPropagation();
                      onPlayGame(game);
                    }}
                  >
                    <Play size={14} fill="currentColor" />
                    <span>Jogar</span>
                  </button>
                </div>
              </div>

              <div className="game-card-body">
                <h3 className="game-card-title" title={game.title}>
                  {game.title}
                </h3>
                <div className="game-card-sub">
                  <span>{formatPlaytime(game.playtime_seconds)}</span>
                  <span>{sourceLabel(game.source)}</span>
                </div>
              </div>
            </article>
          ))}
        </div>
      ) : (
        <div className="installed-list">
          {filteredGames.map((game) => (
            <div key={game.id} className="installed-row">
              <div className="installed-thumb" onClick={() => onSelectGame(game)} style={{ cursor: "pointer" }}>
                <GameArtwork game={game} variant="thumb" />
              </div>
              <div className="installed-meta">
                <div className="installed-title-line">
                  <span className="installed-title" onClick={() => onSelectGame(game)}>
                    {game.title}
                  </span>
                  <span className="source-chip">{sourceLabel(game.source)}</span>
                  <span className="source-chip">{game.category}</span>
                </div>
                <div className="installed-details">
                  <span>{formatPlaytime(game.playtime_seconds)}</span>
                  <span>•</span>
                  <span>{formatBytes(game.size_bytes)}</span>
                  {game.drive_letter && (
                    <>
                      <span>•</span>
                      <span>Disco {game.drive_letter}</span>
                    </>
                  )}
                </div>
              </div>
              <div className="installed-actions">
                <button
                  type="button"
                  className="glass-btn glass-btn-icon"
                  onClick={() => onToggleFavorite(game)}
                  title={game.is_favorite ? "Remover favorito" : "Favoritar"}
                >
                  <Star
                    size={15}
                    color={game.is_favorite ? "var(--star-color)" : undefined}
                    fill={game.is_favorite ? "var(--star-color)" : "none"}
                  />
                </button>
                <button
                  type="button"
                  className="primary-btn primary-btn-sm"
                  onClick={() => onPlayGame(game)}
                >
                  <Play size={14} fill="currentColor" />
                  <span>Jogar</span>
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
