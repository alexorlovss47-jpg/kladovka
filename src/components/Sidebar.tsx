/** Левая панель: места, программы, диски, избранное. */

import { useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import type { Dict } from "../i18n";
import { fmtSizeWith, placeLabel } from "../format";
import type { AppEntry, DiskInfo, Favorite } from "../types";
import { filterApps } from "../hooks/useApps";
import { Icon } from "./Icon";

type Props = {
  places: DiskInfo[];
  disks: DiskInfo[];
  favorites: Favorite[];
  apps: AppEntry[] | null;
  currentPath: string | undefined;
  t: Dict;
  onGo: (path: string) => void;
  onRemoveFavorite: (path: string) => void;
  onLaunchApp: (path: string) => void;
  onUninstallApp: (app: AppEntry) => void;
  /** Карточка «След программы» (0.2.5): размер и хвосты без удаления. */
  onAppDetails: (app: AppEntry) => void;
  /** Экран «Место» (0.2.9): где живёт карта места. */
  onOpenSpace: () => void;
};

export function Sidebar({
  places,
  disks,
  favorites,
  apps,
  currentPath,
  t,
  onGo,
  onRemoveFavorite,
  onLaunchApp,
  onUninstallApp,
  onAppDetails,
  onOpenSpace,
}: Props) {
  const fmtSize = fmtSizeWith(t);
  const [appsOpen, setAppsOpen] = useState(false);
  const [appQuery, setAppQuery] = useState("");

  const shown = apps ? filterApps(apps, appQuery) : [];

  return (
    <aside className="sidebar">
      <div className="side-title">{t.places}</div>
      {places.map((p) => (
        <button
          key={p.mount}
          className={"side-item" + (currentPath === p.mount ? " active" : "")}
          onClick={() => onGo(p.mount)}
        >
          <span className="side-ico">{p.ico}</span>
          {placeLabel(p.label, t)}
        </button>
      ))}

      {favorites.length > 0 && (
        <>
          <div className="side-title" style={{ marginTop: 18 }}>
            {t.favorites}
          </div>
          {favorites.map((f) => (
            <button
              key={f.path}
              className={"side-item" + (currentPath === f.path ? " active" : "")}
              onClick={() => onGo(f.path)}
              onContextMenu={(ev) => {
                ev.preventDefault();
                onRemoveFavorite(f.path);
              }}
              title={f.path}
            >
              <span className="side-ico"><Icon name="star-filled" size={13} /></span>
              <span className="disk-name">{f.name}</span>
            </button>
          ))}
        </>
      )}

      <div className="side-title side-title-btn" style={{ marginTop: 18 }}>
        <button
          className="side-collapse"
          onClick={() => setAppsOpen((v) => !v)}
          aria-expanded={appsOpen}
        >
          <Icon
            name="chevron"
            size={10}
            style={{ transform: appsOpen ? "rotate(90deg)" : "none", transition: "transform 0.15s" }}
          />
          <span className="side-title-text">{t.appsSection}</span>
          {apps !== null && <span className="side-count">{apps.length}</span>}
        </button>
      </div>
      {appsOpen && (
        <div className="apps-block">
          <input
            className="apps-filter"
            aria-label={t.appsFilter}
            placeholder={t.appsFilter}
            value={appQuery}
            onChange={(e) => setAppQuery(e.target.value)}
          />
          {apps === null ? (
            <div className="apps-note">{t.loading}</div>
          ) : shown.length === 0 ? (
            <div className="apps-note">{appQuery.trim() ? t.appsNoMatch : t.appsEmpty}</div>
          ) : (
            <div className="apps-list">
              {shown.map((a) => {
                const url = a.icon ? convertFileSrc(a.icon) : null;
                return (
                  <button
                    key={a.path}
                    className="side-item app-item"
                    onClick={() => onLaunchApp(a.path)}
                    onContextMenu={(ev) => {
                      ev.preventDefault();
                      onUninstallApp(a);
                    }}
                    title={`${a.name}${a.version ? ` — ${t.appsVersion} ${a.version}` : ""}\n${a.path}\n${t.appsTrash}: ${t.ctxHint}\n${t.appsDetails}: ${t.ctxHint}`}
                  >
                    <span className="side-ico app-ico">
                      {url ? (
                        <img src={url} alt="" width={16} height={16} />
                      ) : (
                        <Icon name="app" size={14} />
                      )}
                    </span>
                    <span className="disk-name">{a.name}</span>
                    {/* Размер — из кэша, если уже считали; «не считали»
                        не показываем как «0 байт» (правило 0.2.5). */}
                    {a.size_bytes !== null && (
                      <span className="app-size">{fmtSize(a.size_bytes)}</span>
                    )}
                    <span
                      className="app-menu-btn"
                      role="button"
                      tabIndex={0}
                      aria-label={t.appsDetails}
                      title={t.appsDetails}
                      onClick={(ev) => {
                        ev.stopPropagation();
                        onAppDetails(a);
                      }}
                      onKeyDown={(ev) => {
                        if (ev.key === "Enter" || ev.key === " ") {
                          ev.preventDefault();
                          ev.stopPropagation();
                          onAppDetails(a);
                        }
                      }}
                    >
                      ⋯
                    </span>
                  </button>
                );
              })}
            </div>
          )}
        </div>
      )}

      <div className="side-title" style={{ marginTop: 18 }}>
        {t.disks}
      </div>
      {disks.map((d) => (
        <div key={d.mount} className="disk-group">
          <button
            className={"side-item" + (currentPath === d.mount ? " active" : "")}
            onClick={() => onGo(d.mount)}
          >
            <span className="side-ico">{d.removable ? "💾" : "🖥"}</span>
            <span className="disk-name">{d.label}</span>
          </button>
          {d.total > 0 && (
            <div className="disk-bar">
              <div className="disk-track">
                <div
                  className="disk-fill"
                  style={{ width: `${Math.min(100, ((d.total - d.available) / d.total) * 100)}%` }}
                />
              </div>
              <div className="disk-label">
                {fmtSize(d.available)} {t.freeOf} {fmtSize(d.total)}
              </div>
            </div>
          )}
        </div>
      ))}

      <button className="space-plaque" onClick={onOpenSpace} title={t.spaceScreenHint}>
        <span>
          <Icon name="pie" size={13} /> {t.spaceScreen}
        </span>
        <span className="space-plaque-sub">{t.spaceScreenHint}</span>
      </button>
    </aside>
  );
}
