import { FolderOpen, Image as ImageIcon, Plus, X } from "lucide-react";
import { useState, type FormEvent } from "react";
import { pickExecutableFile, pickImageFile } from "../api";
import type { AddManualGameInput } from "../types";

interface AddGameModalProps {
  onClose: () => void;
  onSubmit: (input: AddManualGameInput) => Promise<void>;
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

function filenameStem(fullPath: string): string {
  const parts = fullPath.split(/[\\/]/);
  const file = parts[parts.length - 1] ?? "";
  return file.replace(/\.[^.]+$/, "");
}

export function AddGameModal({ onClose, onSubmit }: AddGameModalProps) {
  const [executablePath, setExecutablePath] = useState("");
  const [title, setTitle] = useState("");
  const [category, setCategory] = useState("Ação");
  const [coverPath, setCoverPath] = useState("");
  const [launchArgs, setLaunchArgs] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleBrowseExe = async () => {
    const picked = await pickExecutableFile();
    if (!picked) return;
    setExecutablePath(picked);
    if (!title.trim()) {
      setTitle(filenameStem(picked));
    }
    setError(null);
  };

  const handleBrowseCover = async () => {
    const picked = await pickImageFile();
    if (picked) {
      setCoverPath(picked);
    }
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!executablePath.trim()) {
      setError("Selecione ou informe o caminho de um arquivo .exe válido.");
      return;
    }

    setSubmitting(true);
    setError(null);
    try {
      await onSubmit({
        title: title.trim() || filenameStem(executablePath),
        executable_path: executablePath.trim(),
        category,
        cover_path: coverPath.trim() || undefined,
        launch_args: launchArgs.trim() || undefined,
      });
      onClose();
    } catch (err) {
      setError(typeof err === "string" ? err : String(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div
        className="modal-card"
        role="dialog"
        aria-modal="true"
        aria-labelledby="add-game-title"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="modal-header">
          <h3 id="add-game-title">Adicionar Executável Manualmente</h3>
          <button
            type="button"
            className="icon-btn-subtle"
            onClick={onClose}
            aria-label="Fechar janela"
          >
            <X size={16} />
          </button>
        </div>

        <form onSubmit={handleSubmit} style={{ display: "flex", flexDirection: "column", gap: "14px" }}>
          <div className="form-field">
            <label htmlFor="manual-exe-path">Executável do jogo (.exe)</label>
            <div className="form-input-row">
              <input
                id="manual-exe-path"
                type="text"
                className="text-input"
                placeholder="Ex.: H:\GTAVEnhanced\GTA5_Enhanced.exe"
                value={executablePath}
                onChange={(e) => {
                  setExecutablePath(e.target.value);
                  if (!title.trim() && e.target.value.toLowerCase().endsWith(".exe")) {
                    setTitle(filenameStem(e.target.value));
                  }
                }}
              />
              <button type="button" className="glass-btn" onClick={handleBrowseExe}>
                <FolderOpen size={15} />
                <span>Procurar</span>
              </button>
            </div>
          </div>

          <div className="form-field">
            <label htmlFor="manual-game-title">Nome do jogo</label>
            <input
              id="manual-game-title"
              type="text"
              className="text-input"
              placeholder="Nome exibido na biblioteca"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
            />
          </div>

          <div className="form-field">
            <label htmlFor="manual-game-category">Categoria</label>
            <select
              id="manual-game-category"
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
            <label htmlFor="manual-game-cover">Capa personalizada (opcional)</label>
            <div className="form-input-row">
              <input
                id="manual-game-cover"
                type="text"
                className="text-input"
                placeholder="Deixe vazio para usar o ícone real do executável"
                value={coverPath}
                onChange={(e) => setCoverPath(e.target.value)}
              />
              <button type="button" className="glass-btn" onClick={handleBrowseCover}>
                <ImageIcon size={15} />
                <span>Imagem</span>
              </button>
            </div>
          </div>

          <div className="form-field">
            <label htmlFor="manual-launch-args">Argumentos de inicialização (opcional)</label>
            <input
              id="manual-launch-args"
              type="text"
              className="text-input"
              placeholder="Ex.: -fullscreen -novid"
              value={launchArgs}
              onChange={(e) => setLaunchArgs(e.target.value)}
            />
          </div>

          {error && <div className="form-error">{error}</div>}

          <div className="modal-actions">
            <button type="button" className="glass-btn" onClick={onClose}>
              Cancelar
            </button>
            <button type="submit" className="primary-btn primary-btn-sm" disabled={submitting}>
              <Plus size={15} />
              <span>{submitting ? "Adicionando..." : "Adicionar à Biblioteca"}</span>
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
