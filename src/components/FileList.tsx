/** Список файлов: шапка с сортировкой и строки (list / compact / grid). */

import { useEffect, useRef, useState } from "react";
import type { Dict } from "../i18n";
import { fmtDate, fmtSizeWith, iconFor } from "../format";
import type { Entry, SortDir, SortKey, ViewMode } from "../types";

type Props = {
  t: Dict;
  entries: Entry[];
  selection: Set<string>;
  renaming: string | null;
  renameValue: string;
  loading: boolean;
  error: string | null;
  sortKey: SortKey;
  sortDir: SortDir;
  viewMode: ViewMode;
  onSort: (k: SortKey) => void;
  onClickEntry: (e: Entry, ev: React.MouseEvent) => void;
  /** Прямоугольник мышью: выделить всё между якорем и последним задетым рядом. */
  onDragSelect: (anchor: string | null, path: string, additive: boolean) => void;
  onOpenEntry: (e: Entry) => void;
  onContextEntry: (e: Entry, ev: React.MouseEvent) => void;
  onContextEmpty: (ev: React.MouseEvent) => void;
  onRenameValue: (v: string) => void;
  onCommitRename: (path: string, name: string) => void;
  onCancelRename: () => void;
  onEmptyClick: (ev: React.MouseEvent) => void;
  listRef: React.RefObject<HTMLDivElement | null>;
};

export function FileList({
  t,
  entries,
  selection,
  renaming,
  renameValue,
  loading,
  error,
  sortKey,
  sortDir,
  viewMode,
  onSort,
  onClickEntry,
  onDragSelect,
  onOpenEntry,
  onContextEntry,
  onContextEmpty,
  onRenameValue,
  onCommitRename,
  onCancelRename,
  onEmptyClick,
  listRef,
}: Props) {
  const fmtSize = fmtSizeWith(t);
  const arrow = (k: SortKey) =>
    sortKey === k ? <span className="th-arrow">{sortDir === 1 ? "▲" : "▼"}</span> : null;

  // Enter и клик мимо сохраняют имя (как в Finder), Escape отменяет.
  const renameDone = useRef(false);
  useEffect(() => {
    renameDone.current = false;
  }, [renaming]);

  // Протяжка мышью: от нажатия до отпускания выделяется диапазон,
  // как резиновая рамка в Finder. Кнопка зажата — рисуем рамку.
  const dragRef = useRef<{ startX: number; startY: number; anchor: string | null; additive: boolean } | null>(
    null,
  );
  const [band, setBand] = useState<{ x1: number; y1: number; x2: number; y2: number } | null>(null);
  const lastHit = useRef<string | null>(null);
  // Протяжка только что закончилась: следующий click по пустому месту
  // пришёл от неё же и не должен сбрасывать выделение.
  const justDragged = useRef(false);

  useEffect(() => {
    if (!band) return;
    const onMove = (ev: MouseEvent) => {
      setBand((b) => (b ? { ...b, x2: ev.clientX, y2: ev.clientY } : b));
      // Кто под курсором: подсвечиваем и запоминаем последний задетый ряд.
      const el = document.elementFromPoint(ev.clientX, ev.clientY);
      const row = el?.closest?.(".row") as HTMLElement | null;
      const path = row?.dataset.path ?? null;
      if (path && path !== lastHit.current && dragRef.current) {
        // Первый задетый ряд становится якорем: диапазон считается от него,
        // а не от выделения, оставшегося с прошлого раза.
        if (dragRef.current.anchor === null) dragRef.current.anchor = path;
        lastHit.current = path;
        onDragSelect(dragRef.current.anchor, path, dragRef.current.additive);
      }
    };
    const onUp = () => {
      // Если рамка реально рисовалась — помечаем, что следующая click-нотификация
      // порождена этой же протяжкой, и её надо проглотить.
      if (dragRef.current?.anchor !== null && dragRef.current?.anchor !== undefined) {
        justDragged.current = true;
        // Страховка: если click почему-то не придёт, флаг не залипнет.
        setTimeout(() => {
          justDragged.current = false;
        }, 300);
      }
      dragRef.current = null;
      lastHit.current = null;
      setBand(null);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, [band, onDragSelect]);

  const finishRename = (path: string, save: boolean) => {
    if (renameDone.current) return;
    renameDone.current = true;
    if (save) onCommitRename(path, renameValue);
    else onCancelRename();
  };

  const renameInput = (e: Entry) => (
    <input
      className="rename-input"
      autoFocus
      value={renameValue}
      onChange={(ev) => onRenameValue(ev.target.value)}
      onBlur={() => finishRename(e.path, true)}
      onClick={(ev) => ev.stopPropagation()}
      onDoubleClick={(ev) => ev.stopPropagation()}
      onKeyDown={(ev) => {
        if (ev.key === "Enter") finishRename(e.path, true);
        if (ev.key === "Escape") finishRename(e.path, false);
      }}
    />
  );

  const isGrid = viewMode === "grid";
  const isCompact = viewMode === "compact";

  return (
    <>
      {!isGrid && (
        <div className="list-head">
          <span style={{ width: 28 }} />
          <button
            type="button"
            className={"th" + (sortKey === "name" ? " sorted" : "")}
            style={{ flex: 1 }}
            onClick={() => onSort("name")}
            aria-sort={sortKey === "name" ? (sortDir === 1 ? "ascending" : "descending") : "none"}
          >
            {t.colName}
            {arrow("name")}
          </button>
          <button
            type="button"
            className={"th" + (sortKey === "size" ? " sorted" : "")}
            style={{ width: 110, textAlign: "right" }}
            onClick={() => onSort("size")}
            aria-sort={sortKey === "size" ? (sortDir === 1 ? "ascending" : "descending") : "none"}
          >
            {t.colSize}
            {arrow("size")}
          </button>
          {!isCompact && (
            <button
              type="button"
              className={"th" + (sortKey === "date" ? " sorted" : "")}
              style={{ width: 150, textAlign: "right" }}
              onClick={() => onSort("date")}
              aria-sort={sortKey === "date" ? (sortDir === 1 ? "ascending" : "descending") : "none"}
            >
              {t.colModified}
              {arrow("date")}
            </button>
          )}
        </div>
      )}

      {/* unslop-anything-ignore clickable-div */}
      <div
        className={"list" + (isGrid ? " grid" : "") + (isCompact ? " compact" : "")}
        ref={listRef}
        tabIndex={0}
        role="list"
        aria-label={t.colName}
        onKeyDown={(ev) => {
          // Стрелки/F2/⌘C ловит глобальный обработчик; здесь только переносим
          // фокус на выделенную строку, чтобы ::selection не съедал подсветку.
          if (ev.key === "ArrowDown" || ev.key === "ArrowUp") {
            const rows = ev.currentTarget.querySelectorAll<HTMLElement>(".row.selected");
            rows[0]?.focus();
          }
        }}
        onClick={(ev) => {
          // Клик, которым закончилась протяжка, не должен снимать выделение.
          if (justDragged.current) {
            justDragged.current = false;
            return;
          }
          onEmptyClick(ev);
        }}
        onMouseDown={(ev) => {
          // Протяжка начинается только с пустого места (по строке — обычный клик)
          // и только левой кнопкой.
          if (ev.button !== 0 || ev.target !== ev.currentTarget) return;
          dragRef.current = {
            startX: ev.clientX,
            startY: ev.clientY,
            anchor: null,
            additive: ev.metaKey || ev.ctrlKey || ev.shiftKey,
          };
          // Рамка появляется после небольшого сдвига, чтобы обычный клик не мигал.
          const sx = ev.clientX;
          const sy = ev.clientY;
          const arm = (m: MouseEvent) => {
            if (Math.abs(m.clientX - sx) > 3 || Math.abs(m.clientY - sy) > 3) {
              setBand({ x1: sx, y1: sy, x2: m.clientX, y2: m.clientY });
              window.removeEventListener("mousemove", arm);
            }
          };
          window.addEventListener("mousemove", arm);
          window.addEventListener(
            "mouseup",
            () => window.removeEventListener("mousemove", arm),
            { once: true },
          );
        }}
        onContextMenu={(ev) => {
          if (ev.target === ev.currentTarget) onContextEmpty(ev);
        }}
      >
        {band && (
          <div
            className="band"
            style={{
              left: Math.min(band.x1, band.x2),
              top: Math.min(band.y1, band.y2),
              width: Math.abs(band.x2 - band.x1),
              height: Math.abs(band.y2 - band.y1),
            }}
          />
        )}
        {loading && <div className="loading">{t.loading}</div>}
        {!loading && entries.length === 0 && !error && <div className="empty">{t.empty}</div>}

        {entries.map((e) => (
          /* unslop-anything-ignore clickable-div */
          <div
            key={e.path}
            className={
              "row" +
              (selection.has(e.path) ? " selected" : "") +
              (e.is_dir ? " dir" : "") +
              (e.is_hidden ? " hidden" : "") +
              (isGrid ? " grid-cell" : "")
            }
            onClick={(ev) => {
              if (renaming === e.path) return;
              onClickEntry(e, ev);
            }}
            data-path={e.path}
            onDoubleClick={() => onOpenEntry(e)}
            onContextMenu={(ev) => onContextEntry(e, ev)}
            title={e.name}
            onKeyDown={(ev) => {
              // Строка в фокусе (после Tab на списке): Enter открывает, Space выделяет.
              if (ev.key === "Enter") {
                ev.preventDefault();
                onOpenEntry(e);
              } else if (ev.key === " ") {
                ev.preventDefault();
                onClickEntry(e, ev as unknown as React.MouseEvent);
              }
            }}
            role="listitem"
            tabIndex={-1}
            aria-selected={selection.has(e.path)}
          >
            <span className="ico">{iconFor(e)}</span>
            {renaming === e.path ? (
              renameInput(e)
            ) : (
              <span className="name">
                {e.name}
                {e.is_symlink ? <span className="sym">→</span> : null}
              </span>
            )}
            {isGrid ? (
              <span className="size">{e.is_dir ? "" : fmtSize(e.size)}</span>
            ) : (
              <>
                <span className="size">{e.is_dir ? "—" : fmtSize(e.size)}</span>
                {!isCompact && <span className="date">{fmtDate(e.modified)}</span>}
              </>
            )}
          </div>
        ))}
      </div>
    </>
  );
}
