/** Верхняя панель: история, крошки, поиск, создание, переключатели. */

import type { Dict } from "../i18n";
import { useEffect } from "react";
import { fileTemplates } from "../format";
import { Icon } from "./Icon";
import type { Crumb, ViewMode } from "../types";

type Props = {
  t: Dict;
  crumbs: Crumb[];
  canBack: boolean;
  canForward: boolean;
  canUp: boolean;
  query: string;
  showHidden: boolean;
  newMenu: boolean;
  viewMode: ViewMode;
  onBack: () => void;
  onForward: () => void;
  onUp: () => void;
  onGo: (path: string) => void;
  onQueryChange: (v: string) => void;
  onSearch: () => void;
  onClearSearch: () => void;
  onToggleSearchMenu?: () => void;
  searchMenu?: boolean;
  children?: React.ReactNode;
  onToggleNewMenu: () => void;
  onNewFolder: () => void;
  onNewFile: (ext?: string) => void;
  onToggleHidden: () => void;
  onRefresh: () => void;
  onOpenSettings: () => void;
  onOpenShortcuts: () => void;
  onViewMode?: (v: ViewMode) => void;
  onTogglePreview?: () => void;
  previewOpen?: boolean;
  onToggleDualPane?: () => void;
  dualPane?: boolean;
};

export function Toolbar({
  t,
  crumbs,
  canBack,
  canForward,
  canUp,
  query,
  showHidden,
  newMenu,
  viewMode,
  onBack,
  onForward,
  onUp,
  onGo,
  onQueryChange,
  onSearch,
  onClearSearch,
  onToggleSearchMenu,
  searchMenu,
  children,
  onToggleNewMenu,
  onNewFolder,
  onNewFile,
  onToggleHidden,
  onRefresh,
  onOpenSettings,
  onOpenShortcuts,
  onViewMode,
  onTogglePreview,
  previewOpen,
  onToggleDualPane,
  dualPane,
}: Props) {
  const templates = fileTemplates(t);

  // Escape закрывает меню расширенного поиска, не трогая остальной интерфейс.
  useEffect(() => {
    if (!searchMenu || !onToggleSearchMenu) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onToggleSearchMenu();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [searchMenu, onToggleSearchMenu]);

  return (
    <div className="toolbar">
      <button className="tb" onClick={onBack} disabled={!canBack} title={t.back}>
        <Icon name="back" />
      </button>
      <button className="tb" onClick={onForward} disabled={!canForward} title={t.forward}>
        <Icon name="forward" />
      </button>
      <button className="tb" onClick={onUp} disabled={!canUp} title={t.up}>
        <Icon name="up" />
      </button>

      <div className="crumbs">
        {crumbs.map((c, i) => (
          <span key={c.path}>
            <button className="crumb" onClick={() => onGo(c.path)}>
              {c.label}
            </button>
            {i < crumbs.length - 1 && <span className="crumb-sep">/</span>}
          </span>
        ))}
      </div>

      <div className="search-wrap">
        <input
          className="search"
          aria-label={t.searchPlaceholder}
          placeholder={t.searchPlaceholder}
          value={query}
          onChange={(e) => onQueryChange(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") onSearch();
            if (e.key === "Escape") onClearSearch();
          }}
        />
        {onToggleSearchMenu && (
          <button
            className={"search-adv" + (searchMenu ? " on" : "")}
            onClick={onToggleSearchMenu}
            title={t.searchMenuHint}
            aria-label={t.searchMenuHint}
          >
            <Icon name="up" size={12} style={{ transform: "rotate(180deg)" }} />
          </button>
        )}
        {searchMenu && children}
      </div>

      <div className="new-menu-wrap">
        <button className="tb new-btn" onClick={onToggleNewMenu} title={t.create}>
          + <span className="new-caret">▾</span>
        </button>
        {newMenu && (
          <>
            {/* unslop-anything-ignore clickable-div */}
            <div className="menu-backdrop" onClick={onToggleNewMenu} />
            <div className="menu">
              <button className="menu-item" onClick={onNewFolder}>
                <span className="menu-ico"><Icon name="new-folder" /></span> {t.newFolder}
              </button>
              <div className="menu-sep" />
              <div className="menu-label">{t.newFile}</div>
              {templates.map((tpl) => (
                <button key={tpl.ext} className="menu-item" onClick={() => onNewFile(tpl.ext)}>
                  <span className="menu-ico">{tpl.icon}</span> {tpl.label}
                  <span className="menu-ext">.{tpl.ext}</span>
                </button>
              ))}
            </div>
          </>
        )}
      </div>

      <button
        className={"tb" + (showHidden ? " on" : "")}
        onClick={onToggleHidden}
        title={t.showHidden}
      >
        <Icon name="eye" />
      </button>
      <button className="tb" onClick={onRefresh} title={t.refresh}>
        <Icon name="refresh" />
      </button>
      {onTogglePreview && (
        <button
          className={"tb" + (previewOpen ? " on" : "")}
          onClick={onTogglePreview}
          title={t.togglePreview}
        >
          <Icon name="preview" />
        </button>
      )}
      {onViewMode && (
        <button
          className="tb"
          title={`${t.viewMode}: ${viewMode === "list" ? t.viewList : viewMode === "grid" ? t.viewGrid : t.viewCompact}`}
          onClick={() => onViewMode(viewMode === "list" ? "grid" : viewMode === "grid" ? "compact" : "list")}
        >
          <Icon name={viewMode === "grid" ? "view-grid" : "view-list"} />
        </button>
      )}
      {onToggleDualPane && (
        <button
          className={"tb" + (dualPane ? " on" : "")}
          onClick={onToggleDualPane}
          title={t.toggleDualPane}
        >
          <Icon name="dual-pane" />
        </button>
      )}
      <button className="tb" onClick={onOpenSettings} title={t.settings}>
        <Icon name="settings" />
      </button>
      <button className="tb" onClick={onOpenShortcuts} title={t.shortcuts}>
        <Icon name="keyboard" />
      </button>
    </div>
  );
}
