import { ArrowRight, Clock, FolderSearch, Play, Plus, Radar, Star } from "lucide-react";
import {
  formatBytes,
  formatPlaytime,
  formatSessionClock,
  sourceLabel,
} from "../api";
import type { Game } from "../types";
import { GameArtwork } from "./GameArtwork";

interface HomeViewProps {
  games: Game[];
  onPlayGame: (game: Game) => void;
  onSelectGame: (game: Game) => void;
  onToggleFavorite: (game: Game) => void;
  onOpenAddModal: () => void;
  onScanNow: () => void;
  onGoToLibrary: () => void;
  scanning: boolean;
}

export function HomeView({
  games,
  onPlayGame,
  onSelectGame,
  onToggleFavorite,
  onOpenAddModal,
  onScanNow,
  onGoToLibrary,
  scanning,
}: HomeViewProps) {
  if (games.length === 0) {
    return (
      <div className="empty-state" style={{ marginTop: "32px" }}>
        <div className="empty-icon-wrap">
          <Radar size={26} />
        </div>
        <h3>Nenhum jogo detectado ainda</h3>
        <p>
          O Nexus Game Hub lê somente jogos reais instalados no seu computador — sem títulos
          fictícios. Execute o scanner local ou adicione manualmente qualquer executável (.exe).
        </p>
        <div style={{ display: "flex", gap: "10px", marginTop: "6px" }}>
          <button
            type="button"
            className="primary-btn"
            onClick={onScanNow}
            disabled={scanning}
          >
            <FolderSearch size={16} />
            <span>{scanning ? "Escaneando PC..." : "Escanear Jogos no PC"}</span>
          </button>
          <button type="button" className="glass-btn" onClick={onOpenAddModal}>
            <Plus size={16} />
            <span>Adicionar Executável (.exe)</span>
          </button>
        </div>
      </div>
    );
  }

  // Pick featured game: currently running > most recently played > highest playtime > first with hero art > first
  const sortedForHome = [...games].sort((a, b) => {
    if (a.is_running !== b.is_running) return a.is_running ? -1 : 1;
    if (a.last_played !== b.last_played) {
      return (b.last_played ?? "").localeCompare(a.last_played ?? "");
    }
    if (a.playtime_seconds !== b.playtime_seconds) {
      return b.playtime_seconds - a.playtime_seconds;
    }
    const aHasArt = a.hero_path || a.cover_path ? 1 : 0;
    const bHasArt = b.hero_path || b.cover_path ? 1 : 0;
    if (aHasArt !== bHasArt) return bHasArt - aHasArt;
    return b.size_bytes - a.size_bytes;
  });

  const featured = sortedForHome[0];
  const continueGames = sortedForHome.slice(0, 4);
  const totalSeconds = games.reduce((acc, g) => acc + g.playtime_seconds, 0);
  const installedCount = games.filter((g) => g.is_installed).length;

  return (
    <div>
      <section className="hero-card" aria-label={`Jogo em destaque: ${featured.title}`}>
        <div style={{ position: "absolute", inset: 0 }}>
          <GameArtwork game={featured} variant="hero" className="hero-bg-img" />
        </div>
        <div className="hero-scrim" />

        {featured.is_running && (
          <span className="hero-live-corner">
            <span className="pulse-dot" style={{ background: "#34d399" }} />
            Jogando agora • {formatSessionClock(featured.current_session_seconds)}
          </span>
        )}

        <div className="hero-content">
          <h1 className="hero-title">{featured.title}</h1>

          <div className="hero-meta-line">
            <span>{sourceLabel(featured.source)}</span>
            {featured.drive_letter && (
              <>
                <span>•</span>
                <span>Disco {featured.drive_letter}</span>
              </>
            )}
            <span>•</span>
            <span>{formatBytes(featured.size_bytes)}</span>
          </div>

          <div className="hero-actions">
            <button
              type="button"
              className="primary-btn"
              onClick={() => onPlayGame(featured)}
            >
              <Play size={16} fill="currentColor" />
              <span>{featured.is_running ? "Abrir novamente" : "Jogar"}</span>
            </button>

            <span className="hero-playtime">
              <Clock size={15} />
              <span>{formatPlaytime(featured.playtime_seconds)}</span>
            </span>

            <button
              type="button"
              className="hero-secondary-pill"
              onClick={() => onSelectGame(featured)}
            >
              Detalhes
            </button>
          </div>
        </div>
      </section>

      <div className="section-heading">
        <span>Continuar Jogando</span>
        <button
          type="button"
          className="section-link-btn"
          onClick={onGoToLibrary}
        >
          <span>Ver biblioteca ({games.length})</span>
          <ArrowRight size={14} />
        </button>
      </div>

      <div className="continue-grid">
        {continueGames.map((game) => (
          <article
            key={game.id}
            className="continue-card"
            onClick={() => onSelectGame(game)}
          >
            <div className="continue-art">
              <GameArtwork game={game} variant="header" />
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
                <Star
                  size={14}
                  fill={game.is_favorite ? "currentColor" : "none"}
                />
              </button>
            </div>

            <div className="continue-info">
              <h3 className="continue-title" title={game.title}>
                {game.title}
              </h3>
              <div className="continue-meta">
                <span>{formatPlaytime(game.playtime_seconds)}</span>
                <span>{sourceLabel(game.source)}</span>
              </div>
            </div>
          </article>
        ))}
      </div>

      <div className="ops-strip">
        <div className="ops-facts">
          <span className="ops-fact">
            Biblioteca: <strong>{games.length}</strong>{" "}
            {games.length === 1 ? "jogo" : "jogos"}
          </span>
          <span className="ops-fact">
            Instalados: <strong>{installedCount}</strong>
          </span>
          <span className="ops-fact">
            Tempo total registrado: <strong>{formatPlaytime(totalSeconds)}</strong>
          </span>
        </div>

        <div style={{ display: "flex", gap: "8px" }}>
          <button type="button" className="glass-btn" onClick={onOpenAddModal}>
            <Plus size={14} />
            <span>Adicionar Jogo</span>
          </button>
        </div>
      </div>
    </div>
  );
}
