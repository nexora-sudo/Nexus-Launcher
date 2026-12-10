import {
  FolderOpen,
  Globe,
  Image as ImageIcon,
  Play,
  RotateCcw,
  Save,
  Star,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useState } from "react";
import {
  formatBytes,
  formatLastPlayed,
  formatPlaytime,
  formatSessionClock,
  pickExecutableFile,
  pickImageFile,
  sourceLabel,
} from "../api";
import type { Game, UpdateGameInput } from "../types";
import { GameArtwork } from "./GameArtwork";

interface GameDetailDrawerProps {
  game: Game;
  onClose: () => void;
  onPlay: (game: Game) => void;
  onToggleFavorite: (game: Game) => void;
  onOpenFolder: (game: Game) => void;
  onSave: (input: UpdateGameInput) => Promise<void>;
  onRemove: (game: Game) => Promise<void>;
  onFetchCoverOnline: (game: Game) => Promise<void>;
  onSetManualCover: (game: Game, imagePath: string) => Promise<void>;
  onClearManualCover: (game: Game) => Promise<void>;
}

const CATEGORIES = [
  "Ação",
  "Aventura",
  "RPG",
  "FPS",
  "Corrida",
  "Esportes",
  "Simulação",
  "Estratégia",
  "Multiplayer",
  "Indie",
  "Outros",
];

export function GameDetailDrawer({
  game,
  onClose,
  onPlay,
  onToggleFavorite,
  onOpenFolder,
  onSave,
  onRemove,
  onFetchCoverOnline,
  onSetManualCover,
  onClearManualCover,
}: GameDetailDrawerProps) {
  const [title, setTitle] = useState(game.title);
  const [category, setCategory] = useState(game.category);
  const [exePath, setExePath] = useState(game.executable_path);
  const [launchArgs, setLaunchArgs] = useState(game.launch_args);
  const [saving, setSaving] = useState(false);
  const [fetchingCover, setFetchingCover] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setTitle(game.title);
    setCategory(game.category);
    setExePath(game.executable_path);
    setLaunchArgs(game.launch_args);
    setError(null);
  }, [game.id]);

  const handleSave = async () => {
    setSaving(true);
    setError(null);
    try {
      await onSave({
        id: game.id,
        title: title.trim() || game.title,
        category,
        executable_path: exePath.trim(),
        launch_args: launchArgs,
      });
    } catch (err) {
      setError(typeof err === "string" ? err : String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleFetchOnline = async () => {
    setFetchingCover(true);
    setError(null);
    try {
      await onFetchCoverOnline(game);
    } catch (err) {
      setError(typeof err === "string" ? err : String(err));
    } finally {
      setFetchingCover(false);
    }
  };

  const handlePickManualCover = async () => {
    const picked = await pickImageFile();
    if (!picked) return;
    setFetchingCover(true);
    setError(null);
    try {
      await onSetManualCover(game, picked);
    } catch (err) {
      setError(typeof err === "string" ? err : String(err));
    } finally {
      setFetchingCover(false);
    }
  };

  const handleResetManualCover = async () => {
    setFetchingCover(true);
    setError(null);
    try {
      await onClearManualCover(game);
    } catch (err) {
      setError(typeof err === "string" ? err : String(err));
    } finally {
      setFetchingCover(false);
    }
  };

  const coverQualityText = game.cover_path
    ? game.cover_width && game.cover_height
      ? `${game.cover_source ?? "Capa local"} • ${game.cover_width}×${game.cover_height} px`
      : game.cover_source ?? "Capa local"
    : "Sem capa de alta resolução (fallback elegante ativo)";

  return (
    <div className="drawer-backdrop" onClick={onClose}>
      <aside
        className="drawer-panel"
        aria-label={`Detalhes de ${game.title}`}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <h3 style={{ margin: 0, fontSize: "1.06rem" }}>{game.title}</h3>
          <button
            type="button"
            className="icon-btn-subtle"
            onClick={onClose}
            aria-label="Fechar detalhes"
          >
            <X size={16} />
          </button>
        </div>

        <div className="drawer-hero">
          <GameArtwork game={game} variant="hero" />
          {game.is_running && (
            <span className="card-running-pill">
              <span className="pulse-dot" style={{ background: "#34d399" }} />
              Jogando • {formatSessionClock(game.current_session_seconds)}
            </span>
          )}
        </div>

        <div style={{ display: "flex", gap: "8px", flexWrap: "wrap" }}>
          <button
            type="button"
            className="primary-btn"
            style={{ flex: 1 }}
            onClick={() => onPlay(game)}
          >
            <Play size={16} fill="currentColor" />
            <span>{game.is_running ? "Abrir novamente" : "Jogar agora"}</span>
          </button>

          <button
            type="button"
            className="glass-btn"
            onClick={() => onToggleFavorite(game)}
            title={game.is_favorite ? "Remover favorito" : "Favoritar"}
          >
            <Star
              size={15}
              color={game.is_favorite ? "var(--star-color)" : undefined}
              fill={game.is_favorite ? "var(--star-color)" : "none"}
            />
            <span>{game.is_favorite ? "Favorito" : "Favoritar"}</span>
          </button>

          <button
            type="button"
            className="glass-btn"
            onClick={() => onOpenFolder(game)}
            title="Abrir pasta no Windows Explorer"
          >
            <FolderOpen size={15} />
          </button>
        </div>

        <div className="meta-grid">
          <div className="meta-box">
            <span>Tempo Total Jogado</span>
            <strong>{formatPlaytime(game.playtime_seconds)}</strong>
          </div>
          <div className="meta-box">
            <span>Última Sessão</span>
            <strong>{formatLastPlayed(game.last_played)}</strong>
          </div>
          <div className="meta-box">
            <span>Tamanho em Disco</span>
            <strong>
              {formatBytes(game.size_bytes)} {game.drive_letter ? `(${game.drive_letter})` : ""}
            </strong>
          </div>
          <div className="meta-box">
            <span>Origem</span>
            <strong>{sourceLabel(game.source)}</strong>
          </div>
        </div>

        {/* Dedicated Cover Management Section */}
        <div className="drawer-cover-box">
          <div className="drawer-cover-thumb">
            <GameArtwork game={game} variant="cover" />
          </div>
          <div className="drawer-cover-info">
            <strong>Capa da Biblioteca</strong>
            <span className="drawer-cover-meta">{coverQualityText}</span>
            <div className="drawer-cover-actions">
              <button
                type="button"
                className="glass-btn"
                style={{ height: "30px", padding: "0 10px", fontSize: "0.76rem" }}
                onClick={handleFetchOnline}
                disabled={fetchingCover}
              >
                <Globe size={13} className={fetchingCover ? "spin" : ""} />
                <span>{fetchingCover ? "Buscando..." : "Buscar Online"}</span>
              </button>

              <button
                type="button"
                className="glass-btn"
                style={{ height: "30px", padding: "0 10px", fontSize: "0.76rem" }}
                onClick={handlePickManualCover}
                disabled={fetchingCover}
              >
                <ImageIcon size={13} />
                <span>Substituir</span>
              </button>

              {game.manual_cover && (
                <button
                  type="button"
                  className="glass-btn"
                  style={{ height: "30px", padding: "0 10px", fontSize: "0.76rem" }}
                  onClick={handleResetManualCover}
                  disabled={fetchingCover}
                  title="Remover substituição manual"
                >
                  <RotateCcw size={13} />
                </button>
              )}
            </div>
          </div>
        </div>

        <div className="form-field">
          <label htmlFor="edit-title">Nome exibido</label>
          <input
            id="edit-title"
            type="text"
            className="text-input"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
          />
        </div>

        <div className="form-field">
          <label htmlFor="edit-category">Categoria</label>
          <select
            id="edit-category"
            className="glass-select"
            style={{ height: "38px" }}
            value={category}
            onChange={(e) => setCategory(e.target.value)}
          >
            {CATEGORIES.map((c) => (
              <option key={c} value={c}>
                {c}
              </option>
            ))}
          </select>
        </div>

        <div className="form-field">
          <label htmlFor="edit-exe">Executável monitorado</label>
          <div className="form-input-row">
            <input
              id="edit-exe"
              type="text"
              className="text-input"
              value={exePath}
              onChange={(e) => setExePath(e.target.value)}
            />
            <button
              type="button"
              className="glass-btn"
              onClick={async () => {
                const picked = await pickExecutableFile();
                if (picked) setExePath(picked);
              }}
            >
              <FolderOpen size={14} />
            </button>
          </div>
        </div>

        <div className="form-field">
          <label htmlFor="edit-args">Argumentos de inicialização</label>
          <input
            id="edit-args"
            type="text"
            className="text-input"
            placeholder="Ex.: -windowed"
            value={launchArgs}
            onChange={(e) => setLaunchArgs(e.target.value)}
          />
        </div>

        {game.match_executables.length > 0 && (
          <div className="form-field">
            <label>Processos rastreados automaticamente</label>
            <div className="code-path">{game.match_executables.join(", ")}</div>
          </div>
        )}

        {error && <div className="form-error">{error}</div>}

        <div
          style={{
            display: "flex",
            justifyContent: "space-between",
            alignItems: "center",
            gap: "10px",
            marginTop: "6px",
          }}
        >
          <button
            type="button"
            className="danger-btn"
            onClick={() => onRemove(game)}
          >
            <Trash2 size={14} />
            <span>Remover</span>
          </button>

          <button
            type="button"
            className="primary-btn primary-btn-sm"
            onClick={handleSave}
            disabled={saving}
          >
            <Save size={14} />
            <span>{saving ? "Salvando..." : "Salvar Alterações"}</span>
          </button>
        </div>
      </aside>
    </div>
  );
}
