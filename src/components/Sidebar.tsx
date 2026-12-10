import {
  Download,
  HardDrive,
  Home,
  LayoutGrid,
  RefreshCw,
  Settings,
  Star,
} from "lucide-react";
import { formatBytes } from "../api";
import type { DiskInfo, NavTab } from "../types";
import { NexusLogo } from "./NexusLogo";

interface SidebarProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  disks: DiskInfo[];
  onRefreshDisks: () => void;
  refreshingDisks: boolean;
  totalGames: number;
  installedCount: number;
  favoritesCount: number;
  runningGamesCount: number;
  activeGameTitle: string | null;
}

export function Sidebar({
  activeTab,
  onSelectTab,
  disks,
  onRefreshDisks,
  refreshingDisks,
  totalGames,
  installedCount,
  favoritesCount,
  runningGamesCount,
  activeGameTitle,
}: SidebarProps) {
  return (
    <aside className="nexus-sidebar" aria-label="Navegação principal">
      <div className="sidebar-brand" data-tauri-drag-region>
        <NexusLogo size={40} />
        <div className="brand-text" data-tauri-drag-region>
          <span className="brand-name" data-tauri-drag-region>
            Nexus
          </span>
          <span className="brand-sub" data-tauri-drag-region>
            Game Hub
          </span>
        </div>
      </div>

      <nav className="sidebar-nav" aria-label="Abas principais">
        <button
          type="button"
          className={`nav-item ${activeTab === "home" ? "active" : ""}`}
          onClick={() => onSelectTab("home")}
        >
          <span className="nav-item-left">
            <Home size={18} strokeWidth={1.9} />
            <span>Início</span>
          </span>
        </button>

        <button
          type="button"
          className={`nav-item ${activeTab === "library" ? "active" : ""}`}
          onClick={() => onSelectTab("library")}
        >
          <span className="nav-item-left">
            <LayoutGrid size={18} strokeWidth={1.9} />
            <span>Biblioteca</span>
          </span>
          <span className="nav-count">{totalGames}</span>
        </button>

        <button
          type="button"
          className={`nav-item ${activeTab === "installed" ? "active" : ""}`}
          onClick={() => onSelectTab("installed")}
        >
          <span className="nav-item-left">
            <Download size={18} strokeWidth={1.9} />
            <span>Instalados</span>
          </span>
          <span className="nav-count">{installedCount}</span>
        </button>

        <button
          type="button"
          className={`nav-item ${activeTab === "favorites" ? "active" : ""}`}
          onClick={() => onSelectTab("favorites")}
        >
          <span className="nav-item-left">
            <Star size={18} strokeWidth={1.9} />
            <span>Favoritos</span>
          </span>
          <span className="nav-count">{favoritesCount}</span>
        </button>
      </nav>

      <section className="storage-panel" aria-label="Armazenamento local">
        <div className="storage-header">
          <div className="storage-title">
            <HardDrive size={15} strokeWidth={2} />
            <span>Armazenamento</span>
          </div>
          <button
            type="button"
            className="icon-btn-subtle"
            onClick={onRefreshDisks}
            title="Atualizar leitura de SSDs e HDs"
            aria-label="Atualizar discos"
          >
            <RefreshCw size={13} className={refreshingDisks ? "spin" : ""} />
          </button>
        </div>

        <div className="storage-list">
          {disks.length === 0 ? (
            <div style={{ fontSize: "0.78rem", color: "var(--text-muted)" }}>
              Lendo discos do Windows...
            </div>
          ) : (
            disks.map((disk) => {
              const lowSpace = disk.used_percent >= 88;
              return (
                <div
                  key={disk.letter}
                  className="disk-item"
                  title={`${disk.disk_type} (${disk.letter}) ${disk.label} — Livre: ${formatBytes(disk.free_bytes)} de ${formatBytes(disk.total_bytes)} (${disk.used_percent.toFixed(0)}% usado)`}
                >
                  <div className="disk-row-top">
                    <span className="disk-name">
                      <span className="disk-type-tag">{disk.disk_type}</span>
                      <span>({disk.letter})</span>
                    </span>
                    <span className="disk-capacity-text">
                      {formatBytes(disk.free_bytes)} livre
                    </span>
                  </div>
                  <div className="disk-bar-track">
                    <div
                      className={`disk-bar-fill ${lowSpace ? "low-space" : ""}`}
                      style={{
                        transform: `scaleX(${Math.min(1, Math.max(0.02, disk.used_percent / 100))})`,
                      }}
                    />
                  </div>
                  <div className="disk-sub-row">
                    <span>{disk.label}</span>
                    <span>Total: {formatBytes(disk.total_bytes)}</span>
                  </div>
                </div>
              );
            })
          )}
        </div>
      </section>

      <div className="sidebar-footer">
        <div
          className={`tracker-pill ${runningGamesCount > 0 ? "live" : ""}`}
          title="Monitor de processos ativo em segundo plano — conta horas mesmo abrindo o jogo fora do Nexus"
        >
          <span className="pulse-dot" />
          <span
            style={{
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
          >
            {runningGamesCount > 0
              ? `Jogando: ${activeGameTitle ?? `${runningGamesCount} ativo(s)`}`
              : "Monitor de horas ativo"}
          </span>
        </div>

        <button
          type="button"
          className={`nav-item ${activeTab === "settings" ? "active" : ""}`}
          onClick={() => onSelectTab("settings")}
        >
          <span className="nav-item-left">
            <Settings size={18} strokeWidth={1.9} />
            <span>Configurações</span>
          </span>
        </button>
      </div>
    </aside>
  );
}
