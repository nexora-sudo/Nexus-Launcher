import { useEffect, useState } from "react";
import { loadLocalImage } from "../api";
import type { Game } from "../types";

interface GameArtworkProps {
  game: Game;
  variant: "cover" | "hero" | "header" | "thumb";
  className?: string;
}

function initialsFromTitle(title: string): string {
  const words = title
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (words.length === 0) return "NX";
  if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
  return (words[0][0] + words[1][0]).toUpperCase();
}

export function GameArtwork({ game, variant, className = "" }: GameArtworkProps) {
  const preferredPath =
    variant === "hero"
      ? game.hero_path ?? game.header_path ?? game.cover_path
      : variant === "header"
        ? game.header_path ?? game.hero_path ?? game.cover_path
        : game.cover_path ?? game.header_path ?? game.hero_path;

  const cacheKey = `${game.cover_width ?? 0}x${game.cover_height ?? 0}-${game.manual_cover ? "m" : "a"}`;
  const [src, setSrc] = useState<string | null>(null);
  const [loading, setLoading] = useState<boolean>(Boolean(preferredPath));
  const [errored, setErrored] = useState<boolean>(false);

  useEffect(() => {
    let active = true;
    setErrored(false);
    if (!preferredPath) {
      setSrc(null);
      setLoading(false);
      return;
    }
    setLoading(true);
    loadLocalImage(preferredPath, cacheKey).then((dataUrl) => {
      if (!active) return;
      if (dataUrl) {
        setSrc(dataUrl);
      } else {
        setSrc(null);
      }
      setLoading(false);
    });
    return () => {
      active = false;
    };
  }, [preferredPath, cacheKey]);

  if (src && !errored) {
    return (
      <img
        src={src}
        alt={game.title}
        className={`artwork-img ${className}`}
        draggable={false}
        loading="lazy"
        onError={() => setErrored(true)}
      />
    );
  }

  if (loading) {
    return <div className={`artwork-skeleton ${className}`} aria-hidden="true" />;
  }

  if (variant === "hero") {
    return (
      <div className={`artwork-fallback artwork-hero-stage ${className}`}>
        <div className="artwork-hero-crest">
          {game.icon_data_url ? (
            <img
              src={game.icon_data_url}
              alt=""
              className="artwork-exe-icon hero-lg"
              draggable={false}
            />
          ) : (
            <div className="artwork-monogram hero-lg">
              {initialsFromTitle(game.title)}
            </div>
          )}
        </div>
      </div>
    );
  }

  return (
    <div className={`artwork-fallback artwork-elegant-fallback ${className}`}>
      <div className="artwork-fallback-frame">
        {game.icon_data_url ? (
          <img
            src={game.icon_data_url}
            alt=""
            className={`artwork-exe-icon ${variant === "thumb" ? "compact" : ""}`}
            draggable={false}
          />
        ) : (
          <div className="artwork-monogram">{initialsFromTitle(game.title)}</div>
        )}
      </div>
    </div>
  );
}
