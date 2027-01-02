import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { dict, resolveLang, type Lang, type Dict } from "./i18n";
import { loadSoundSettings, playSound, type SoundSettings } from "./sounds";
import { usePanels } from "./hooks/usePanels";
import { useUpdateCheck } from "./hooks/useUpdateCheck";
import { UpdateBanner } from "./components/UpdateBanner";
import { useFileOperations } from "./hooks/useFileOperations";
import { useOperations } from "./hooks/useOperations";
import { useFavorites, usePrefs } from "./hooks/useFavorites";
import { useApps } from "./hooks/useApps";
import { useKeymap, prettyCombo, eventToCombo } from "./hooks/useKeymap";
import { usePreview } from "./hooks/usePreview";
import { useExtras } from "./hooks/useExtras";
import {
  useAdvancedSearch,
  applyQuickFilter,
  isFilterActive,
  DEFAULT_QUICK,
} from "./hooks/useSearch";
import { setDateLocale } from "./format";
import { selectablePaths } from "./leftovers";
import { Sidebar } from "./components/Sidebar";
import { Panel } from "./components/Panel";
import { ShortcutsModal } from "./components/ShortcutsModal";
import { KeymapModal } from "./components/KeymapModal";
import { SettingsModal } from "./components/SettingsModal";
import { CreateDialog } from "./components/CreateDialog";
import { ConflictDialog } from "./components/ConflictDialog";
import { UninstallDialog } from "./components/UninstallDialog";
import { AppFootprintModal } from "./components/AppFootprintModal";
import { FolderExplainModal } from "./components/FolderExplainModal";
import { SpaceMapModal } from "./components/SpaceMapModal";
import { SpacePanel } from "./components/SpacePanel";
import type { AppEntry, AppFootprint, LeftoverEntry, RemovalOutcome } from "./types";
import { OperationsPanel } from "./components/OperationsPanel";
import { ContextMenu, type MenuTarget } from "./components/ContextMenu";
import { PreviewPane } from "./components/PreviewPane";
import { SearchDialog } from "./components/SearchDialog";
import { ExtrasDialog } from "./components/ExtrasDialog";
import { OnboardingModal } from "./components/OnboardingModal";
import { shouldShowOnboarding, dismissOnboarding } from "./onboarding";
import type {
  ActionName,
  ClipboardState,
  DiskInfo,
  Entry,
  ThemePref,
  QuickFilter,
  SearchFilter,
} from "./types";
import "./App.css";

let lastMouse: { x: number; y: number } | null = null;
window.addEventListener("mousemove", (e) => {
  const scale = window.devicePixelRatio || 1;
  lastMouse = { x: e.screenX * scale, y: e.screenY * scale };
});


/** Контекстное меню: где и для чего открыто. */
type MenuState = { x: number; y: number; panelId: string; target: MenuTarget } | null;

export default function App() {
  // ---------- настройки ----------
  const [langPref, setLangPref] = useState<Lang | "auto">(
    () => (localStorage.getItem("kladovka-lang") as Lang | "auto") || "auto",
  );
  const [themePref, setThemePref] = useState<ThemePref>(
    () => (localStorage.getItem("kladovka-theme") as ThemePref) || "auto",
  );
  const [soundSettings, setSoundSettings] = useState<SoundSettings>(() => loadSoundSettings());
  const lang: Lang = resolveLang(langPref);
  const t: Dict = dict[lang];
  setDateLocale(lang);

  const { prefs, update: updatePrefs } = usePrefs();
  const { apps, setApps, reload: reloadApps } = useApps(true);
  const [home, setHome] = useState<string | null>(null);
  const [places, setPlaces] = useState<DiskInfo[]>([]);
  const [disks, setDisks] = useState<DiskInfo[]>([]);
  const [clipboard, setClipboard] = useState<ClipboardState | null>(null);
  const [menu, setMenu] = useState<MenuState>(null);
  const [newMenuPane, setNewMenuPane] = useState<string | null>(null);
  const [uninstall, setUninstall] = useState<{ app: AppEntry; error: string | null; busy: boolean; done: boolean; partial: boolean; protectedPaths: string[] } | null>(null);
  const [leftovers, setLeftovers] = useState<LeftoverEntry[] | null>(null);
  // Карточка «След программы» (0.2.5): программа, для которой открыт просмотр.
  const [footprintApp, setFootprintApp] = useState<AppEntry | null>(null);
  // «Объяснить, что здесь лежит» (0.2.6): папка, для которой открыт разбор.
  const [explainPath, setExplainPath] = useState<string | null>(null);
  // «Карта места» (0.2.7): папка, для которой открыт разбор.
  const [spacePath, setSpacePath] = useState<string | null>(null);
  // Экран «Место» (0.2.9): полноразмерная карта из сайдбара.
  const [spaceScreen, setSpaceScreen] = useState(false);

  // Пересчёт следа из карточки: обновляем размеры в списке программ,
  // чтобы сайдбар сразу показал честные числа без перезапуска.
  const onFootprintCalculated = useCallback((path: string, fp: AppFootprint) => {
    setApps((prev) =>
      prev
        ? prev.map((a) =>
            a.path === path
              ? {
                  ...a,
                  size_bytes: fp.size_bytes,
                  leftovers_bytes: fp.leftovers_bytes,
                  leftovers_count: fp.leftovers_count,
                  protected: fp.protected,
                }
              : a,
          )
        : prev,
    );
  }, []);
  // Выбранные хвосты живут здесь, а не в панели: главная кнопка диалога
  // убирает приложение и отмеченные хвосты одним групповым запросом.
  const [checkedLeftovers, setCheckedLeftovers] = useState<Set<string>>(new Set());

  // Скан хвостов при открытии диалога удаления (этап 2.1).
  useEffect(() => {
    if (!uninstall) {
      setLeftovers(null);
      return;
    }
    const bid = uninstall.app.bundle_id;
    if (!bid) {
      setLeftovers([]);
      return;
    }
    let cancelled = false;
    setLeftovers(null);
    setCheckedLeftovers(new Set());
    invoke<LeftoverEntry[]>("find_app_leftovers", { bundleId: bid, appName: uninstall.app.name })
      .then((r) => {
        if (!cancelled) setLeftovers(r);
      })
      .catch(() => {
        if (!cancelled) setLeftovers([]);
      });
    return () => {
      cancelled = true;
    };
  }, [uninstall?.app]);

  const toggleLeftover = useCallback((path: string) => {
    setCheckedLeftovers((prev) => {
      const next = new Set(prev);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  }, []);

  const checkAllLeftovers = useCallback(() => {
    setCheckedLeftovers((prev) => {
      if (!leftovers || leftovers.length === 0) return prev;
      // Отмечаем только те хвосты, которые система даст убрать: защищённые
      // контейнеры macOS удалить нельзя, и их выбор только ронял бы удаление.
      const selectable = selectablePaths(leftovers);
      const allChecked =
        selectable.length > 0 && selectable.every((p) => prev.has(p));
      return allChecked ? new Set<string>() : new Set(selectable);
    });
  }, [leftovers]);

  // Один проход после любого группового удаления: реально убранное уходит
  // из списка И из выбора, остаток остаётся отмеченным для повторной попытки.
  const applyOutcome = useCallback((outcome: RemovalOutcome | null, requested: string[]) => {
    const removed = new Set(outcome?.removed ?? []);
    setLeftovers((prev) => (prev ? prev.filter((l) => !removed.has(l.path)) : prev));
    setCheckedLeftovers((prev) => {
      const next = new Set<string>();
      for (const path of prev) {
        if (!removed.has(path) && requested.includes(path)) next.add(path);
      }
      return next;
    });
  }, []);

  const confirmUninstall = useCallback(async () => {
    if (!uninstall || uninstall.busy) return;
    const appPath = uninstall.app.path;
    const bid = uninstall.app.bundle_id;
    const selected = [...checkedLeftovers].filter((path) =>
      (leftovers ?? []).some((l) => l.path === path),
    );
    setUninstall((u) => (u ? { ...u, busy: true, error: null } : u));
    try {
      // ОДИН групповой вызов: backend убирает программу и все отмеченные
      // хвосты одним проходом; permission-отказные пути уезжают одним
      // привилегированным диалогом (раньше было два — на программу и хвосты).
      const groupOutcome = await invoke<RemovalOutcome>("uninstall_app_group", {
        path: appPath,
        leftoverPaths: selected,
        bundleId: bid,
        appName: uninstall.app.name,
      });
      const appRemoved = groupOutcome.removed.includes(appPath);
      const outcome: RemovalOutcome | null = groupOutcome;
      applyOutcome(outcome, selected);
      const failed = [...(appRemoved ? [] : [appPath]), ...(outcome?.failed ?? [])];
      const partial = failed.length > 0;
      setUninstall((u) =>
        u
          ? {
              ...u,
              busy: false,
              done: appRemoved,
              partial,
              protectedPaths: outcome?.protected_paths ?? [],
              error: outcome?.error ?? null,
            }
          : u,
      );
      if (appRemoved) reloadApps();
      if (bid) {
        try {
          const fresh = await invoke<LeftoverEntry[]>("find_app_leftovers", { bundleId: bid, appName: uninstall.app.name });
          setLeftovers(fresh);
          setCheckedLeftovers((prev) => {
            const alive = new Set(fresh.map((l) => l.path));
            const next = new Set<string>();
            for (const path of prev) if (alive.has(path)) next.add(path);
            return next;
          });
        } catch {
          /* скан не критичен — список останется как был */
        }
      }
    } catch (err) {
      const msg = String(err);
      setUninstall((u) => (u ? { ...u, busy: false, error: msg } : u));
    }
  }, [uninstall, checkedLeftovers, leftovers, applyOutcome, reloadApps]);

  const trashLeftovers = useCallback(
    async (paths: string[]) => {
      if (!uninstall || uninstall.busy) return;
      setUninstall((u) => (u ? { ...u, busy: true, error: null } : u));
      try {
        const outcome = await invoke<RemovalOutcome>("trash_leftovers", {
          paths,
          bundleId: uninstall.app.bundle_id,
        });
        applyOutcome(outcome, paths);
        setUninstall((u) =>
          u
            ? { ...u, busy: false, error: outcome.error ?? null, partial: outcome.failed.length > 0, protectedPaths: outcome.protected_paths ?? [] }
            : u,
        );
      } catch (err) {
        setUninstall((u) => (u ? { ...u, busy: false, error: String(err) } : u));
      }
    },
    [uninstall, applyOutcome]
  );
  const [showSettings, setShowSettings] = useState(false);
  const [showShortcuts, setShowShortcuts] = useState(false);
  const [showOnboarding, setShowOnboarding] = useState(() => shouldShowOnboarding(localStorage));
  const closeOnboarding = useCallback(() => {
    dismissOnboarding(localStorage);
    setShowOnboarding(false);
  }, []);
  const [showKeymap, setShowKeymap] = useState(false);
  const [dropActive, setDropActive] = useState(false);
  const [previewOpen, setPreviewOpen] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const [searchMenuPane, setSearchMenuPane] = useState<string | null>(null);
  const [searchMode, setSearchMode] = useState<"filter" | "duplicates" | "largest">("filter");
  const [extrasOpen, setExtrasOpen] = useState(false);
  const [quickFilter, setQuickFilter] = useState<QuickFilter>(DEFAULT_QUICK);
  const [searchFilter, setSearchFilter] = useState<SearchFilter>({
    query: "",
    extension: null,
    min_size: null,
    max_size: null,
    modified_after: null,
    modified_before: null,
    include_hidden: false,
    include_dirs: true,
    include_files: true,
    max_depth: 20,
    limit: 500,
  });

  const keymap = useKeymap();
  const favs = useFavorites();
  const api = usePanels(prefs.showHidden, home);
  const update = useUpdateCheck();

  // Активная панель и её срез.
  const activeId = api.activePanelId;
  const { tab: activeTab, entries: activeEntries } = api.slice(activeId);

  // Предпросмотр: показываем ровно один выделенный файл.
  const previewTarget =
    activeTab && activeTab.selection.size === 1 ? [...activeTab.selection][0] : null;
  const previewEntry = previewTarget
    ? (activeEntries.find((e) => e.path === previewTarget) ?? null)
    : null;
  const preview = usePreview(previewTarget, previewOpen);
  const adv = useAdvancedSearch();

  // ---------- операции ----------
  const doRefreshAll = useCallback(() => api.refreshAll(), [api]);

  const ops = useFileOperations({
    sounds: soundSettings,
    currentPath: activeTab?.listing?.path,
    // Занятость имён проверяем по содержимому папки, а не по результатам поиска.
    entries: activeTab?.listing?.entries ?? [],
    refresh: doRefreshAll,
    setError: (msg) => api.setError(activeId, msg),
    t,
    clearClipboard: () => setClipboard(null),
  });

  const operations = useOperations({ sounds: soundSettings, onFinished: doRefreshAll });

  // То, что реально видно в списке: с учётом быстрого фильтра.
  const visibleEntries = isFilterActive(quickFilter)
    ? applyQuickFilter(activeEntries, quickFilter)
    : activeEntries;

  // Режим двух панелей: восстановить при запуске, затем запоминать.
  const dualRestored = useRef(false);
  useEffect(() => {
    if (!home) return;
    if (!dualRestored.current) {
      dualRestored.current = true;
      if (prefs.dualPane && !api.dualPane) api.toggleDualPane();
      return;
    }
    if (prefs.dualPane !== api.dualPane) updatePrefs({ dualPane: api.dualPane });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [home, api.dualPane]);

  // ---------- окружение ----------
  useEffect(() => {
    (async () => {
      const injected = (window as unknown as { __KLADOVKA_START_PATH__?: string })
        .__KLADOVKA_START_PATH__;
      const h = injected ?? (await invoke<string>("home_dir"));
      setHome(h);
      setPlaces(await invoke<DiskInfo[]>("special_dirs"));
      setDisks(await invoke<DiskInfo[]>("disk_info"));
    })();
  }, []);

  useEffect(() => {
    let alive = true;
    const sync = async () => {
      try {
        const next = await invoke<DiskInfo[]>("disk_info");
        if (!alive) return;
        setDisks((prev) => {
          const key = (x: DiskInfo[]) => x.map((d) => `${d.mount}:${d.total}`).join("|");
          return key(prev) === key(next) ? prev : next;
        });
      } catch {
        /* диск могли отключить в момент чтения */
      }
    };
    const timer = window.setInterval(sync, 3000);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, []);

  // Тема.
  useEffect(() => {
    const root = document.documentElement;
    if (themePref === "auto") root.removeAttribute("data-theme");
    else root.setAttribute("data-theme", themePref);
  }, [themePref]);

  // Приём файлов из Finder.
  useEffect(() => {
    let unlisten: (() => void) | null = null;
    let cancelled = false;
    getCurrentWebview()
      .onDragDropEvent((ev) => {
        const p = ev.payload;
        if (p.type === "enter") {
          setDropActive(true);
        } else if (p.type === "leave") {
          setDropActive(false);
        } else if (p.type === "drop") {
          setDropActive(false);
          const dest = activeTab?.listing?.path;
          if (!p.paths.length || !dest) return;
          const sources = p.paths.filter((s) => s.slice(0, s.lastIndexOf("/")) !== dest);
          if (!sources.length) return;
          playSound("drop", soundSettings);
          void ops.runTransfer("copy", sources, dest, "rename");
        }
      })
      .then((f) => {
        if (cancelled) f();
        else unlisten = f;
      });
    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  }, [activeTab?.listing?.path, ops, soundSettings]);

  // ---------- действия ----------
  const openEntry = useCallback(
    (e: Entry) => {
      if (e.is_dir) {
        playSound("select", soundSettings);
        api.go(activeId, e.path);
      } else {
        invoke("open_path", { path: e.path }).catch((err) => api.setError(activeId, String(err)));
      }
    },
    [api, activeId, soundSettings],
  );

  const doNewWindow = useCallback(async (path?: string) => {
    try {
      await invoke<string>("new_window", { path: path ?? null });
    } catch (e) {
      console.error(e);
    }
  }, []);

  const activeSelection = activeTab?.selection ?? new Set<string>();
  const singleSelection = activeSelection.size === 1 ? [...activeSelection][0] : null;

  const startRenameOf = useCallback(() => {
    if (!singleSelection) return;
    const e = activeEntries.find((x) => x.path === singleSelection);
    if (e) ops.startRename(e);
  }, [singleSelection, activeEntries, ops]);

  const trashSelection = useCallback(() => {
    const paths = [...activeSelection];
    void ops.trash(paths);
  }, [activeSelection, ops]);

  // ---------- хоткеи ----------
  const actions = useMemo<Record<ActionName, () => void>>(
    () => ({
      newTab: () => api.addTab(activeId, activeTab?.listing?.path),
      closeTab: () => activeTab && api.closeTab(activeId, activeTab.id),
      nextTab: () => api.cycleTab(activeId, 1),
      prevTab: () => api.cycleTab(activeId, -1),
      focusOtherPane: () => api.focusOtherPane(),
      toggleDualPane: () => api.toggleDualPane(),
      newWindow: () => void doNewWindow(activeTab?.listing?.path),
      newFolder: () => ops.setDialog({ kind: "dir", value: t.defaultFolderName }),
      goUp: () => api.goUp(activeId),
      goBack: () => api.goBack(activeId),
      goForward: () => api.goForward(activeId),
      openEntry: () => {
        if (!activeTab?.anchor) return;
        const e = activeEntries.find((x) => x.path === activeTab.anchor);
        if (e) openEntry(e);
      },
      rename: startRenameOf,
      trash: trashSelection,
      // Только видимое: скрытое фильтром нельзя случайно удалить.
      selectAll: () => api.setSelection(activeId, new Set(visibleEntries.map((e) => e.path))),
      copy: () => {
        if (activeSelection.size) setClipboard({ mode: "copy", paths: [...activeSelection] });
      },
      cut: () => {
        if (activeSelection.size) setClipboard({ mode: "cut", paths: [...activeSelection] });
      },
      paste: () => void ops.paste(clipboard),
      focusSearch: () =>
        document.querySelector<HTMLInputElement>(`.pane.active .search`)?.focus(),
      help: () => setShowShortcuts((v) => !v),
      refresh: () => api.refresh(activeId),
      toggleHidden: () => updatePrefs({ showHidden: !prefs.showHidden }),
      togglePreview: () => setPreviewOpen((v) => !v),
      advancedSearch: () => setSearchOpen(true),
      extras: () => setExtrasOpen(true),
    }),
    [
      api,
      activeId,
      activeTab,
      activeEntries,
      visibleEntries,
      activeSelection,
      clipboard,
      ops,
      t,
      doNewWindow,
      openEntry,
      startRenameOf,
      trashSelection,
      prefs.showHidden,
      updatePrefs,
    ],
  );

  useEffect(() => {
    const onKey = (ev: KeyboardEvent) => {
      const el = ev.target as HTMLElement;
      const tag = el?.tagName;
      const typing = tag === "INPUT" || tag === "TEXTAREA" || el?.isContentEditable;

      // Пока открыто окно, действия со списком файлов не выполняются.
      const modalOpen =
        showSettings ||
        showShortcuts ||
        showKeymap ||
        showOnboarding ||
        searchOpen ||
        extrasOpen ||
        spaceScreen ||
        !!uninstall ||
        !!ops.conflict ||
        !!ops.dialog;
      if (modalOpen) {
        const closesHelp =
          showShortcuts && !typing && keymap.actionFor(eventToCombo(ev)) === "help";
        if (ev.key === "Escape" || closesHelp) {
          ev.preventDefault();
          setShowSettings(false);
          setShowShortcuts(false);
          setShowKeymap(false);
          setSearchOpen(false);
          setExtrasOpen(false);
          ops.setConflict(null);
          ops.setDialog(null);
          if (!uninstall?.busy) setUninstall(null);
          if (showOnboarding) closeOnboarding();
        }
        return;
      }
      if (typing) return;
      // Пробел и Enter на кнопке должны нажимать кнопку.
      if (tag === "BUTTON" && (ev.key === " " || ev.key === "Enter")) return;

      // Навигация стрелками не настраивается: она контекстна.
      if (ev.key === "ArrowUp" || ev.key === "ArrowDown") {
        ev.preventDefault();
        if (!visibleEntries.length) return;
        const paths = visibleEntries.map((e) => e.path);
        let idx = activeTab?.anchor ? paths.indexOf(activeTab.anchor) : -1;
        idx = ev.key === "ArrowDown" ? Math.min(idx + 1, paths.length - 1) : Math.max(idx - 1, 0);
        api.setSelection(activeId, new Set([paths[idx]]), paths[idx]);
        // Список прокручивается вслед за выделением.
        requestAnimationFrame(() =>
          document.querySelector(".pane.active .row.selected")?.scrollIntoView({ block: "nearest" }),
        );
        return;
      }
      if (ev.key === "Escape") {
        setMenu(null);
        if (previewOpen) {
          setPreviewOpen(false);
          return;
        }
        api.clearSelection(activeId);
        return;
      }
      // Quick Look: пробел показывает выделенное, не трогая систему настройки.
      if (ev.key === " " && !ev.metaKey && !ev.ctrlKey && !ev.altKey) {
        ev.preventDefault();
        setPreviewOpen((v) => !v);
        return;
      }

      const combo = eventToCombo(ev);
      if (!combo) return;
      const action = keymap.actionFor(combo);
      if (!action) return;
      ev.preventDefault();
      actions[action]();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [
    actions,
    api,
    activeId,
    visibleEntries,
    activeTab,
    keymap,
    previewOpen,
    showSettings,
    showShortcuts,
    showKeymap,
    showOnboarding,
    closeOnboarding,
    searchOpen,
    extrasOpen,
    uninstall,
    ops,
  ]);

  // ---------- контекстное меню ----------
  const openMenuFor = useCallback(
    (panelId: string, target: MenuTarget, ev: React.MouseEvent) => {
      ev.preventDefault();
      ev.stopPropagation();
      api.setActivePanelId(panelId);
      setMenu({ x: ev.clientX, y: ev.clientY, panelId, target });
    },
    [],
  );

  const targetPath = menu?.target.kind === "entry" ? menu.target.path : null;
  const isFavTarget = !!targetPath && favs.isFavorite(targetPath);
  // Панель, на которой открыто меню: selection/entries берём от неё, а не от
  // активной — setState из клика ещё не применился в этом рендере.
  const menuSlice = menu ? api.slice(menu.panelId) : null;
  const extras = useExtras();
  const menuSelection = menuSlice?.tab?.selection ?? new Set<string>();
  const menuSingle = menuSelection.size === 1 ? [...menuSelection][0] : null;

  // ---------- панели ----------
  const paneIds = api.panels.map((p) => p.id);
  const currentPath = activeTab?.listing?.path;

  return (
    <div className={"fm" + (api.dualPane ? " dual" : "")}>
      <Sidebar
        places={places}
        disks={disks}
        favorites={favs.favorites}
        apps={apps}
        currentPath={currentPath}
        t={t}
        onGo={(path) => api.go(activeId, path)}
        onRemoveFavorite={favs.removeFavorite}
        onLaunchApp={(path) => invoke("open_path", { path }).catch(() => {})}
        onUninstallApp={(app) => setUninstall({ app, error: null, busy: false, done: false, partial: false, protectedPaths: [] })}
        onAppDetails={(app) => setFootprintApp(app)}
        onOpenSpace={() => setSpaceScreen(true)}
      />

      <main className="main">
        {update.show && update.available && (
          <UpdateBanner
            t={t}
            info={update.available}
            onDownload={() => void invoke("open_path", { path: update.available!.url }).catch(() => {})}
            onDismiss={update.dismiss}
          />
        )}
        <div className="panes">
        {paneIds.map((pid) => {
          const { panel, tab, entries } = api.slice(pid);
          if (!panel || !tab) return null;
          const paneActive = pid === activeId;
          return (
            <Panel
              key={pid}
              t={t}
              panel={panel}
              tab={tab}
              entries={entries}
              active={paneActive}
              viewMode={prefs.viewMode}
              showHidden={prefs.showHidden}
              newMenu={newMenuPane === pid}
              clipboard={clipboard}
              renaming={ops.renaming}
              renameValue={ops.renameValue}
              onFocus={() => api.setActivePanelId(pid)}
              onSelectTab={(id) => api.selectTab(pid, id)}
              onCloseTab={(id) => api.closeTab(pid, id)}
              onNewTab={() => api.addTab(pid, tab.listing?.path)}
              onBack={() => api.goBack(pid)}
              onForward={() => api.goForward(pid)}
              onUp={() => api.goUp(pid)}
              onGo={(path) => api.go(pid, path)}
              onQueryChange={(v) => api.setQuery(pid, v)}
              onSearch={() => void api.search(pid, tab.query)}
              onClearSearch={() => {
                api.setQuery(pid, "");
                void api.search(pid, "");
              }}
              onToggleSearchMenu={() => setSearchMenuPane((cur) => (cur === pid ? null : pid))}
              searchMenu={searchMenuPane === pid}
              onOpenAdvancedSearch={(mode) => {
                setSearchMenuPane(null);
                setSearchMode(mode);
                setSearchOpen(true);
              }}
              onToggleNewMenu={() => setNewMenuPane((cur) => (cur === pid ? null : pid))}
              onNewFolder={() => {
                setNewMenuPane(null);
                api.setActivePanelId(pid);
                ops.setDialog({ kind: "dir", value: t.defaultFolderName });
              }}
              onNewFile={(ext) => {
                setNewMenuPane(null);
                api.setActivePanelId(pid);
                ops.setDialog({
                  kind: "file",
                  value: ext ? `${t.defaultFileName}.${ext}` : `${t.defaultFileName}.txt`,
                });
              }}
              onToggleHidden={() => updatePrefs({ showHidden: !prefs.showHidden })}
              onRefresh={() => api.refresh(pid)}
              onOpenSettings={() => setShowSettings(true)}
              onOpenShortcuts={() => setShowShortcuts(true)}
              onTogglePreview={() => setPreviewOpen((v) => !v)}
              previewOpen={previewOpen}
              quickFilter={quickFilter}
              onQuickFilterChange={setQuickFilter}
              onSort={(k) => api.setSort(pid, k)}
              onClickEntry={(e, ev, list) => api.clickEntry(pid, e, ev, list)}
              onDragSelect={(anchor, path, additive, list) =>
                api.selectRange(pid, anchor, path, additive, list)
              }
              onOpenEntry={(e) => {
                api.setActivePanelId(pid);
                openEntry(e);
              }}
              onContextEntry={(e, ev) => {
                if (!tab.selection.has(e.path)) {
                  api.setSelection(pid, new Set([e.path]), e.path);
                }
                openMenuFor(pid, { kind: "entry", path: e.path, isDir: e.is_dir }, ev);
              }}
              onContextEmpty={(ev) => openMenuFor(pid, { kind: "empty" }, ev)}
              onRenameValue={ops.setRenameValue}
              onCommitRename={(p, name) => void ops.rename(p, name)}
              onCancelRename={() => ops.setRenaming(null)}
              onClearSelection={() => api.clearSelection(pid)}
              onClearError={() => api.setError(pid, null)}
              onCopy={() => setClipboard({ mode: "copy", paths: [...tab.selection] })}
              onCut={() => setClipboard({ mode: "cut", paths: [...tab.selection] })}
              onTrash={() => void ops.trash([...tab.selection])}
              onRename={() => {
                const sel = [...tab.selection];
                if (sel.length !== 1) return;
                const e = entries.find((x) => x.path === sel[0]);
                if (e) ops.startRename(e);
              }}
              onReveal={() => {
                const sel = [...tab.selection];
                if (sel.length === 1) void invoke("reveal_path", { path: sel[0] });
              }}
              onShare={() => {
                const paths = [...tab.selection];
                if (paths.length) void invoke("share_paths", { paths, x: lastMouse?.x, y: lastMouse?.y });
              }}
              onPaste={() => void ops.paste(clipboard)}
            />
          );
        })}
        </div>

        {previewOpen && (
          <PreviewPane
            t={t}
            entry={previewEntry}
            info={preview.info}
            text={preview.text}
            loading={preview.loading}
            error={preview.error}
            imageUrl={preview.imageUrl}
            onLoadText={preview.loadTextForced}
            onOpen={() => previewEntry && openEntry(previewEntry)}
            onReveal={() => {
              if (previewTarget) void invoke("reveal_path", { path: previewTarget });
            }}
            onClose={() => setPreviewOpen(false)}
          />
        )}

        {dropActive && (
          <div className="drop-overlay">
            <div className="drop-card">{t.dropHint}</div>
          </div>
        )}

        <OperationsPanel
          t={t}
          active={operations.active}
          finished={operations.finished}
          onPause={operations.pause}
          onResume={operations.resume}
          onCancel={operations.cancel}
          onDismiss={operations.dismiss}
        />

        <div className="bottom-hint">
          <span className="bh-item">
            <kbd>↑↓</kbd> {t.scUp}
          </span>
          <span className="bh-item">
            <kbd>{prettyCombo(keymap.keys.newTab)}</kbd> {t.newTab}
          </span>
          <span className="bh-item">
            <kbd>{prettyCombo(keymap.keys.trash)}</kbd> {t.scTrash}
          </span>
          <span className="bh-item">
            <kbd>{prettyCombo(keymap.keys.help)}</kbd> {t.scHelp}
          </span>
          <button className="bh-link" onClick={() => setShowKeymap(true)}>
            {t.shortcutsConfig}
          </button>
        </div>

        {menu && (
          <ContextMenu
            t={t}
            x={menu.x}
            y={menu.y}
            target={menu.target}
            selectionSize={menuSelection.size}
            clipboard={clipboard}
            isFavorite={isFavTarget}
            dualPane={api.dualPane}
            onClose={() => setMenu(null)}
            onOpen={() => {
              if (targetPath) {
                const e = menuSlice?.entries.find((x) => x.path === targetPath);
                if (e) openEntry(e);
              }
            }}
            onReveal={() => targetPath && void invoke("reveal_path", { path: targetPath })}
            onShare={() => {
              const paths = [...menuSelection];
              if (paths.length) void invoke("share_paths", { paths, x: lastMouse?.x, y: lastMouse?.y });
            }}
            onOpenWith={() => {
              if (targetPath) void invoke("open_with", { path: targetPath, x: lastMouse?.x, y: lastMouse?.y });
            }}
            onRename={() => {
              if (!menuSingle) return;
              const e = menuSlice?.entries.find((x) => x.path === menuSingle);
              if (e) ops.startRename(e);
            }}
            onTrash={() => void ops.trash([...menuSelection])}
            onCopy={() => setClipboard({ mode: "copy", paths: [...menuSelection] })}
            onCut={() => setClipboard({ mode: "cut", paths: [...menuSelection] })}
            onPaste={() => void ops.paste(clipboard)}
            onNewFolder={() => ops.setDialog({ kind: "dir", value: t.defaultFolderName })}
            onNewFile={() =>
              ops.setDialog({ kind: "file", value: `${t.defaultFileName}.txt` })
            }
            onRefresh={() => api.refresh(activeId)}
            onToggleFavorite={() => {
              if (!targetPath) return;
              if (isFavTarget) favs.removeFavorite(targetPath);
              else favs.addFavorite(targetPath);
            }}
            onOpenInOtherPane={() => {
              if (!targetPath) return;
              const other = api.panels.find((p) => p.id !== activeId);
              if (other) api.go(other.id, targetPath);
            }}
            onNewWindow={() => void doNewWindow(targetPath ?? currentPath)}
            onExplain={
              menu?.target.kind === "entry" && menu.target.isDir
                ? () => setExplainPath(menu.target.kind === "entry" ? menu.target.path : null)
                : undefined
            }
            onSpaceMap={
              menu?.target.kind === "entry" && menu.target.isDir
                ? () => setSpacePath(menu.target.kind === "entry" ? menu.target.path : null)
                : undefined
            }
            onToggleHidden={() => updatePrefs({ showHidden: !prefs.showHidden })}
            archivesBusy={extras.busy}
            canExtract={!!menuSingle && /\.zip$/i.test(menuSingle)}
            onArchive={() => {
              // Имя по первому выбранному элементу, как в Finder.
              const paths = [...menuSelection];
              if (!paths.length) return;
              const first = paths[0].slice(paths[0].lastIndexOf("/") + 1);
              const base = first.replace(/\.[^.]+$/, "") || "archive";
              const name = paths.length > 1 ? `${base}-${paths.length}` : base;
              const dir = paths[0].slice(0, paths[0].lastIndexOf("/"));
              void extras.archive(paths, `${dir}/${name}.zip`).then((r) => {
                if (r) api.refreshAll();
              });
            }}
            onExtract={() => {
              if (!menuSingle) return;
              const dir = menuSingle.slice(0, menuSingle.lastIndexOf("/"));
              const base = menuSingle.slice(menuSingle.lastIndexOf("/") + 1).replace(/\.[^.]+$/, "");
              void extras.extract(menuSingle, `${dir}/${base}`).then((n) => {
                if (n !== null) api.refreshAll();
              });
            }}
          />
        )}

        {searchOpen && activeTab?.listing && (
          <SearchDialog
            t={t}
            root={activeTab.listing.path}
            filter={searchFilter}
            result={adv.result}
            duplicates={adv.duplicates}
            largest={adv.largest}
            searching={adv.searching}
            error={adv.error}
            onFilterChange={setSearchFilter}
            onSearch={() => void adv.run(activeTab.listing!.path, searchFilter)}
            onFindDuplicates={() => void adv.runDuplicates(activeTab.listing!.path)}
            onFindLargest={() => void adv.runLargest(activeTab.listing!.path)}
            onClear={adv.clear}
            onReveal={(p) => void invoke("reveal_path", { path: p })}
            onGoTo={(p) => {
              // Перейти в каталог, где лежит найденный файл.
              const dir = p.slice(0, p.lastIndexOf("/"));
              setSearchOpen(false);
              api.go(activeId, dir);
            }}
            onClose={() => setSearchOpen(false)}
            initialMode={searchMode}
          />
        )}

        {extrasOpen && activeTab?.listing && (
          <ExtrasDialog
            t={t}
            root={activeTab.listing.path}
            selection={[...activeSelection]}
            onClose={() => setExtrasOpen(false)}
            onRefresh={() => api.refreshAll()}
          />
        )}

        {showShortcuts && (
          <ShortcutsModal t={t} keys={keymap.keys} onClose={() => setShowShortcuts(false)} />
        )}

        {showOnboarding && (
          <OnboardingModal t={t} onClose={closeOnboarding} />
        )}

        {showKeymap && (
          <KeymapModal
            t={t}
            keys={keymap.keys}
            onSet={keymap.setBinding}
            onReset={keymap.resetBinding}
            onResetAll={keymap.resetAll}
            onClose={() => setShowKeymap(false)}
          />
        )}

        {showSettings && (
          <SettingsModal
            t={t}
            langPref={langPref}
            themePref={themePref}
            sounds={soundSettings}
            viewMode={prefs.viewMode}
            onLangChange={(v) => {
              setLangPref(v);
              localStorage.setItem("kladovka-lang", v);
            }}
            onThemeChange={(v) => {
              setThemePref(v);
              localStorage.setItem("kladovka-theme", v);
            }}
            onSoundsChange={setSoundSettings}
            onViewModeChange={(v) => updatePrefs({ viewMode: v })}
            onOpenKeymap={() => {
              setShowSettings(false);
              setShowKeymap(true);
            }}
            appVersion={update.current ?? undefined}
            updateStatus={
              update.checking
                ? t.checkingUpdates
                : update.upToDate
                  ? t.upToDate
                  : null
            }
            onCheckUpdates={() => void update.check()}
            onClose={() => setShowSettings(false)}
          />
        )}

        {ops.conflict && (
          <ConflictDialog
            t={t}
            onChoose={(policy) => {
              const c = ops.conflict;
              ops.setConflict(null);
              if (c) void ops.runTransfer(c.mode, c.paths, c.dest, policy);
            }}
            onCancel={() => ops.setConflict(null)}
          />
        )}

        {ops.dialog && (
          <CreateDialog
            t={t}
            dialog={ops.dialog}
            onChange={ops.setDialog}
            onCommit={() => void ops.commitCreate()}
            onCancel={() => ops.setDialog(null)}
          />
        )}

        {uninstall && (
          <UninstallDialog
            t={t}
            app={uninstall.app}
            error={uninstall.error}
            busy={uninstall.busy}
            done={uninstall.done}
            partial={uninstall.partial}
            protectedPaths={uninstall.protectedPaths}
            leftovers={leftovers}
            checkedLeftovers={checkedLeftovers}
            onToggleLeftover={toggleLeftover}
            onCheckAllLeftovers={checkAllLeftovers}
            onConfirm={() => void confirmUninstall()}
            onCancel={() => setUninstall(null)}
            onTrashLeftovers={(paths) => void trashLeftovers(paths)}
          />
        )}

        {spaceScreen && (
          <SpacePanel
            t={t}
            onClose={() => setSpaceScreen(false)}
            onOpenPath={(path, isDir) => {
              setSpaceScreen(false);
              if (isDir) api.go(activeId, path);
              else invoke("open_path", { path }).catch((err) => api.setError(activeId, String(err)));
            }}
            onReveal={(path) => void invoke("reveal_path", { path })}
            onTrash={async (paths) => {
              try {
                await invoke("trash_paths", { paths });
                api.refreshAll();
                return null;
              } catch (e) {
                return String(e);
              }
            }}
          />
        )}

        {spacePath && !uninstall && !footprintApp && !explainPath && (
          <SpaceMapModal
            t={t}
            path={spacePath}
            onClose={() => setSpacePath(null)}
            onGoTo={(p) => {
              setSpacePath(null);
              api.go(activeId, p);
            }}
          />
        )}

        {explainPath && !uninstall && !footprintApp && (
          <FolderExplainModal
            t={t}
            path={explainPath}
            onClose={() => setExplainPath(null)}
            onGoTo={(p) => {
              setExplainPath(null);
              api.go(activeId, p);
            }}
          />
        )}

        {footprintApp && !uninstall && (
          <AppFootprintModal
            t={t}
            app={footprintApp}
            onClose={() => setFootprintApp(null)}
            onUninstall={(a) => {
              setFootprintApp(null);
              setUninstall({ app: a, error: null, busy: false, done: false, partial: false, protectedPaths: [] });
            }}
            onFootprint={onFootprintCalculated}
          />
        )}
      </main>
    </div>
  );
}
