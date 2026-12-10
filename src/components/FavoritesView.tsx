import { LayoutGrid, Play, Star } from "lucide-react";
import { useMemo } from "react";
import { formatPlaytime, formatSessionClock, sourceLabel } from "../api";
import type { Game } from "../types";
import { GameArtwork } from "./GameArtwork";

interface FavoritesViewProps {
  games: Game[];
  searchQuery: string;
  onPlayGame: (game: Game) => void;
  onSelectGame: (game: Game) => void;
  onToggleFavorite: (game: Game) => void;
  onGoToLibrary: () => void;
}

export function FavoritesView({
  games,
  searchQuery,
  onPlayGame,
  onSelectGame,
  onToggleFavorite,
  onGoToLibrary,
}: FavoritesViewProps) {
  const favorites = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return games
      .filter((g) => g.is_favorite)
      .filter((g) => {
        if (!q) return true;
        return (
          g.title.toLowerCase().includes(q) ||
          g.category.toLowerCase().includes(q) ||
          sourceLabel(g.source).toLowerCase().includes(q)
        );
      })
      .sort((a, b) => b.playtime_seconds - a.playtime_seconds);
  }, [games, searchQuery]);

  return (
    <div>
      <div className="view-header">
        <div className="view-title-group">
          <h1 className="view-title">
            <Star size={23} />
            <span>Favoritos</span>
          </h1>
          <p className="view-subtitle">
            Seus jogos favoritos ({favorites.length})
          </p>
        </div>
      </div>

      {favorites.length === 0 ? (
        <div className="empty-state">
          <div className="empty-icon-wrap">
            <Star size={24} />
          </div>
          <h3>Nenhum jogo marcado como favorito</h3>
          <p>
            Clique na estrela de qualquer jogo em Início, Biblioteca ou Instalados para fixá-lo
            aqui com acesso rápido.
          </p>
          <button type="button" className="primary-btn" onClick={onGoToLibrary}>
            <LayoutGrid size={15} />
            <span>Explorar Biblioteca</span>
          </button>
        </div>
      ) : (
        <div className="library-grid">
          {favorites.map((game) => (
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
                  className="card-fav-btn is-fav"
                  onClick={(e) => {
                    e.stopPropagation();
                    onToggleFavorite(game);
                  }}
                  aria-label={`Remover ${game.title} dos favoritos`}
                  title="Remover dos favoritos"
                >
                  <Star size={14} fill="currentColor" />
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
      )}
    </div>
  );
}
