/** Одна панель: вкладки, тулбар, список, нижняя панель действий. */

import { useRef } from "react";
import type { Dict } from "../i18n";
import { buildCrumbs, fmtSizeWith } from "../format";
import type { ClipboardState, Entry, PanelState, QuickFilter, TabState, ViewMode } from "../types";
import { applyQuickFilter, isFilterActive } from "../hooks/useSearch";
import { TabStrip } from "./TabStrip";
import { Toolbar } from "./Toolbar";
import { FileList } from "./FileList";
import { ActionBar } from "./ActionBar";
import { FilterBar } from "./FilterBar";
import { SearchMenu } from "./SearchMenu";
import { Icon } from "./Icon";

type Props = {
  t: Dict;
  panel: PanelState;
  tab: TabState;
  entries: Entry[];
  active: boolean;
  viewMode: ViewMode;
  showHidden: boolean;
  newMenu: boolean;
  clipboard: ClipboardState | null;
  renaming: string | null;
  renameValue: string;
  onFocus: () => void;
  onSelectTab: (tabId: string) => void;
  onCloseTab: (tabId: string) => void;
  onNewTab: () => void;
  onBack: () => void;
  onForward: () => void;
  onUp: () => void;
  onGo: (path: string) => void;
  onQueryChange: (v: string) => void;
  onSearch: () => void;
  onClearSearch: () => void;
  onToggleSearchMenu: () => void;
  searchMenu: boolean;
  onToggleNewMenu: () => void;
  onNewFolder: () => void;
  onNewFile: (ext?: string) => void;
  onToggleHidden: () => void;
  onRefresh: () => void;
  onOpenSettings: () => void;
  onOpenShortcuts: () => void;
  onTogglePreview: () => void;
  previewOpen: boolean;
  quickFilter: QuickFilter;
  onQuickFilterChange: (f: QuickFilter) => void;
  onOpenAdvancedSearch: (mode: "filter" | "duplicates" | "largest") => void;
  onSort: (k: TabState["sortKey"]) => void;
  onClickEntry: (e: Entry, ev: React.MouseEvent, list: Entry[]) => void;
  onDragSelect: (anchor: string | null, path: string, additive: boolean, list: Entry[]) => void;
  onOpenEntry: (e: Entry) => void;
  onContextEntry: (e: Entry, ev: React.MouseEvent) => void;
  onContextEmpty: (ev: React.MouseEvent) => void;
  onRenameValue: (v: string) => void;
  onCommitRename: (path: string, name: string) => void;
  onCancelRename: () => void;
  onClearSelection: () => void;
  onClearError: () => void;
  onCopy: () => void;
  onCut: () => void;
  onTrash: () => void;
  onRename: () => void;
  onReveal: () => void;
  onShare: () => void;
  onPaste: () => void;
};

export function Panel({
  t,
  panel,
  tab,
  entries,
  active,
  viewMode,
  showHidden,
  newMenu,
  clipboard,
  renaming,
  renameValue,
  onFocus,
  onSelectTab,
  onCloseTab,
  onNewTab,
  onBack,
  onForward,
  onUp,
  onGo,
  onQueryChange,
  onSearch,
  onClearSearch,
  onToggleSearchMenu,
  searchMenu,
  onToggleNewMenu,
  onNewFolder,
  onNewFile,
  onToggleHidden,
  onRefresh,
  onOpenSettings,
  onOpenShortcuts,
  onTogglePreview,
  previewOpen,
  quickFilter,
  onQuickFilterChange,
  onOpenAdvancedSearch,
  onSort,
  onClickEntry,
  onDragSelect,
  onOpenEntry,
  onContextEntry,
  onContextEmpty,
  onRenameValue,
  onCommitRename,
  onCancelRename,
  onClearSelection,
  onClearError,
  onCopy,
  onCut,
  onTrash,
  onRename,
  onReveal,
  onShare,
  onPaste,
}: Props) {
  const listRef = useRef<HTMLDivElement>(null);
  const fmtSize = fmtSizeWith(t);

  const crumbs = buildCrumbs(tab.listing?.path);
  // Фильтр применяется к тому, что уже загружено: без запросов, мгновенно.
  const visible = isFilterActive(quickFilter) ? applyQuickFilter(entries, quickFilter) : entries;
  const selection = tab.selection;
  const totalSize = entries
    .filter((e) => selection.has(e.path) && e.size !== null)
    .reduce((s, e) => s + (e.size ?? 0), 0);

  return (
    <section
      className={"pane" + (active ? " active" : "")}
      onMouseDown={onFocus}
      onFocusCapture={onFocus}
    >
      <TabStrip
        t={t}
        tabs={panel.tabs}
        activeTabId={panel.activeTabId}
        onSelect={onSelectTab}
        onClose={onCloseTab}
        onNew={onNewTab}
      />

      <Toolbar
        t={t}
        crumbs={crumbs}
        canBack={tab.histIdx > 0}
        canForward={tab.histIdx < tab.history.length - 1}
        canUp={!!tab.listing?.parent}
        query={tab.query}
        showHidden={showHidden}
        newMenu={newMenu}
        viewMode={viewMode}
        onBack={onBack}
        onForward={onForward}
        onUp={onUp}
        onGo={onGo}
        onQueryChange={onQueryChange}
        onSearch={onSearch}
        onClearSearch={onClearSearch}
        onToggleSearchMenu={onToggleSearchMenu}
        searchMenu={searchMenu}
        onToggleNewMenu={onToggleNewMenu}
        onNewFolder={onNewFolder}
        onNewFile={onNewFile}
        onToggleHidden={onToggleHidden}
        onRefresh={onRefresh}
        onOpenSettings={onOpenSettings}
        onOpenShortcuts={onOpenShortcuts}
        onTogglePreview={onTogglePreview}
        previewOpen={previewOpen}
      >
        <SearchMenu
          t={t}
          query={tab.query}
          onAdvanced={() => {
            onToggleSearchMenu();
            onOpenAdvancedSearch("filter");
          }}
          onDuplicates={() => {
            onToggleSearchMenu();
            onOpenAdvancedSearch("duplicates");
          }}
          onLargest={() => {
            onToggleSearchMenu();
            onOpenAdvancedSearch("largest");
          }}
          onClose={onToggleSearchMenu}
        />
      </Toolbar>

      {tab.listing && (
        <div className="path-bar">
          <span className="path-text">{tab.listing.path}</span>
          {selection.size > 0 && (
            <span className="sel-info">
              {t.selected} {selection.size}
              {totalSize > 0 ? ` · ${fmtSize(totalSize)}` : ""}
            </span>
          )}
          {tab.searchResults !== null && (
            <span className="sel-info">
              {t.found} {tab.searchResults.length}
            </span>
          )}
        </div>
      )}

      <FilterBar
        t={t}
        filter={quickFilter}
        total={entries.length}
        shown={visible.length}
        onChange={onQuickFilterChange}
      />

      {tab.error && (
        <button
          type="button"
          className="error"
          onClick={onClearError}
          title={t.close}
          aria-label={t.close}
        >
          {tab.error} <span className="err-x"><Icon name="close" size={12} /></span>
        </button>
      )}

      <FileList
        t={t}
        entries={visible}
        selection={selection}
        renaming={renaming}
        renameValue={renameValue}
        loading={tab.loading}
        error={tab.error}
        sortKey={tab.sortKey}
        sortDir={tab.sortDir}
        viewMode={viewMode}
        onSort={onSort}
        onClickEntry={(e, ev) => onClickEntry(e, ev, visible)}
        onDragSelect={(anchor, path, additive) => onDragSelect(anchor, path, additive, visible)}
        onOpenEntry={onOpenEntry}
        onContextEntry={onContextEntry}
        onContextEmpty={onContextEmpty}
        onRenameValue={onRenameValue}
        onCommitRename={onCommitRename}
        onCancelRename={onCancelRename}
        onEmptyClick={(ev) => {
          if (ev.target === ev.currentTarget) onClearSelection();
        }}
        listRef={listRef}
      />

      <ActionBar
        t={t}
        selectionSize={selection.size}
        totalSize={totalSize}
        clipboard={clipboard}
        fmtSize={fmtSize}
        onCopy={onCopy}
        onCut={onCut}
        onTrash={onTrash}
        onRename={onRename}
        onReveal={onReveal}
        onShare={onShare}
        onPaste={onPaste}
      />
    </section>
  );
}
