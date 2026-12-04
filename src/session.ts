/**
 * Сохранение и восстановление сессии (вкладки, пути, сортировка, выделение).
 *
 * Сериализуем только то, что нужно для реставрации состояния панелей при старте:
 * history (пути), histIdx, sortKey/sortDir, selection (Set → массив), anchor.
 * Листинги, ошибки, результаты поиска НЕ сохраняем — они подтянутся при load().
 */

import type { PanelState, SortDir, SortKey } from "./types";

const SESSION_KEY = "kladovka-session";

/** Плоская форма вкладки для JSON (Set → string[], листинг опущен). */
type PersistedTab = {
  id: string;
  history: string[];
  histIdx: number;
  sortKey: SortKey;
  sortDir: SortDir;
  selection: string[];
  anchor: string | null;
};

/** Плоская форма панели. */
type PersistedPanel = {
  id: string;
  tabs: PersistedTab[];
  activeTabId: string;
};

/** Полная сессия. */
export type PersistedSession = {
  version: 1;
  panels: PersistedPanel[];
};

/** Сериализовать массив панелей в JSON-строку для localStorage. */
export function serializeSession(panels: PanelState[]): string {
  const flat: PersistedSession = {
    version: 1,
    panels: panels.map((p) => ({
      id: p.id,
      activeTabId: p.activeTabId,
      tabs: p.tabs.map((t) => ({
        id: t.id,
        history: t.history,
        histIdx: t.histIdx,
        sortKey: t.sortKey,
        sortDir: t.sortDir,
        selection: [...t.selection],
        anchor: t.anchor,
      })),
    })),
  };
  return JSON.stringify(flat);
}

/** Десериализовать JSON-строку из localStorage в полную форму PanelState. */
export function deserializeSession(raw: string): PanelState[] | null {
  try {
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object") return null;
    if (parsed.version !== 1) return null;
    if (!Array.isArray(parsed.panels)) return null;
    
    // Валидация минимальной структуры каждой панели/вкладки.
    for (const panel of parsed.panels) {
      if (!panel || typeof panel.id !== "string") return null;
      if (!Array.isArray(panel.tabs)) return null;
      if (typeof panel.activeTabId !== "string") return null;
      
      for (const tab of panel.tabs) {
        if (!tab || typeof tab.id !== "string") return null;
        if (!Array.isArray(tab.history)) return null;
        if (typeof tab.histIdx !== "number") return null;
        if (!["name", "size", "date"].includes(tab.sortKey)) return null;
        if (![1, -1].includes(tab.sortDir)) return null;
        if (!Array.isArray(tab.selection)) return null;
        if (tab.anchor !== null && typeof tab.anchor !== "string") return null;
      }
    }
    
    // Конвертировать обратно в PanelState (Set вместо массива).
    const panels: PanelState[] = parsed.panels.map((p: PersistedPanel) => ({
      id: p.id,
      activeTabId: p.activeTabId,
      tabs: p.tabs.map((t: PersistedTab) => ({
        id: t.id,
        history: t.history,
        histIdx: t.histIdx,
        listing: null,
        loading: false,
        error: null,
        query: "",
        searchResults: null,
        sortKey: t.sortKey,
        sortDir: t.sortDir,
        selection: new Set(t.selection),
        anchor: t.anchor,
      })),
    }));
    
    return panels;
  } catch {
    return null;
  }
}

/** Прочитать сессию из localStorage. Возвращает [] при отсутствии или порче. */
export function loadSession(storage: Storage): PanelState[] {
  const raw = storage.getItem(SESSION_KEY);
  if (!raw) return [];

  const restored = deserializeSession(raw);
  if (!restored) return [];

  // Санация: вкладки без истории не должны выглядеть «пустой черной дырой» —
  // load() подхватит home. Активная вкладка обязана существовать в панели.
  return restored.map((p) => {
    const tabs = p.tabs.filter((t) => t.history.length > 0);
    if (tabs.length === 0) return p;
    const activeTabId = tabs.some((t) => t.id === p.activeTabId) ? p.activeTabId : tabs[0].id;
    return { ...p, tabs, activeTabId };
  });
}

/** Сохранить сессию в localStorage. */
export function saveSession(storage: Storage, panels: PanelState[]): void {
  try {
    storage.setItem(SESSION_KEY, serializeSession(panels));
  } catch {
    /* приватный режим или переполнение quota */
  }
}