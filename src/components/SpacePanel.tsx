/**
 * Экран «Место» (0.2.9): где живёт карта места.
 *
 * Точка входа — плашка под списком дисков в сайдбаре. Внутри:
 *  - treemap (SVG, без зависимостей) с входом вглубь по клику;
 *  - быстрые действия для выбранной плитки (открыть / показать / в Корзину);
 *  - топ-20 крупнейших файлов и «самые старые большие» (oldest_files).
 *
 * Данные считает тот же бэкенд, что и модалку «Карта места» (space_report):
 * кэш и отмена общие. Escape закрывает экран.
 *
 * Все хуки — ВЫШЕ ранних return (правило 0.2.4).
 */

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Dict } from "../i18n";
import { fmtSizeWith } from "../format";
import { diskUsedPercent } from "../space";
import { layoutTreemap, treemapFromChildren, type TreemapRect } from "../treemap";
import type { Entry, OpProgress, SpaceNode, SpaceReport } from "../types";
import { Icon } from "./Icon";

/** Размер региона раскладки (viewBox; масштабируется CSS). */
const MAP_W = 920;
const MAP_H = 420;
/** Меньше этой плитки — без подписи (не влезет). */
const LABEL_MIN = 54;
/** Сколько детей узла раскладываем внутрь плитки. */
const INNER_LIMIT = 40;

type Props = {
  t: Dict;
  onClose: () => void;
  /** Открыть путь в активной панели (папка — как каталог, файл — приложением). */
  onOpenPath: (path: string, isDir: boolean) => void;
  onReveal: (path: string) => void;
  /** В Корзину с обновлением списков; возвращает текст ошибки или null. */
  onTrash: (paths: string[]) => Promise<string | null>;
};

type MapLayout = {
  outer: TreemapRect[];
  /** Вложенная раскладка для плиток-папок: path -> дети. */
  inner: Map<string, TreemapRect[]>;
};

function mapFor(node: SpaceNode): MapLayout {
  const outer = layoutTreemap(treemapFromChildren(node.children, node.bytes), 0, 0, MAP_W, MAP_H);
  const inner = new Map<string, TreemapRect[]>();
  for (const c of node.children) {
    if (!c.is_dir || c.children.length < 2) continue;
    const kids = c.children.slice(0, INNER_LIMIT);
    inner.set(c.path, layoutTreemap(treemapFromChildren(kids, c.bytes), 0, 0, MAP_W, MAP_H));
  }
  return { outer, inner };
}

export function SpacePanel({ t, onClose, onOpenPath, onReveal, onTrash }: Props) {
  const fmt = fmtSizeWith(t);
  const [root, setRoot] = useState<string | null>(null);
  const [report, setReport] = useState<SpaceReport | null>(null);
  const [nodePath, setNodePath] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [progress, setProgress] = useState<number | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [bigFiles, setBigFiles] = useState<Entry[] | null>(null);
  const [oldFiles, setOldFiles] = useState<Entry[] | null>(null);
  const opIdRef = useRef<number | null>(null);

  // Стартовая папка — домашняя.
  useEffect(() => {
    let cancelled = false;
    void invoke<string>("home_dir")
      .then((h) => {
        if (!cancelled) setRoot(h);
      })
      .catch((e) => {
        if (!cancelled) setError(String(e));
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const loadReport = useCallback(async (path: string, force: boolean) => {
    setLoading(true);
    setError(null);
    setProgress(null);
    setSelected(null);
    opIdRef.current = null;
    try {
      const r = await invoke<SpaceReport>("space_report", { path, depth: 2, force });
      setReport(r);
      setNodePath(r.root);
    } catch (e) {
      const msg = String(e);
      setError(msg.includes("отменено") ? null : msg);
    } finally {
      setLoading(false);
      setProgress(null);
    }
  }, []);

  useEffect(() => {
    if (root) void loadReport(root, false);
  }, [root, loadReport]);

  // Прогресс расчёта: op_id узнаём из первого события kind="space".
  useEffect(() => {
    let un: UnlistenFn | null = null;
    let cancelled = false;
    void listen<OpProgress>("op-progress", (ev) => {
      const p = ev.payload;
      if (p.kind !== "space") return;
      if (p.finished) {
        setProgress(null);
        opIdRef.current = null;
        return;
      }
      if (opIdRef.current === null) opIdRef.current = p.op_id;
      if (p.op_id !== opIdRef.current) return;
      setProgress(p.done);
    }).then((f) => {
      if (cancelled) f();
      else un = f;
    });
    return () => {
      cancelled = true;
      if (un) un();
    };
  }, []);

  const cancel = useCallback(() => {
    if (opIdRef.current !== null) {
      void invoke("space_cancel", { opId: opIdRef.current }).catch(() => undefined);
    }
  }, []);

  // Списки «крупнейшие» и «старые большие» — за текущей папкой карты.
  // Обход полный (18с на домашней с примонтированными облаками), поэтому
  // стартуем с дебаунсом: если за это время юг уже провалился глубже —
  // старый проход отменяем, лишнего обхода дома нет.
  useEffect(() => {
    if (!nodePath) return;
    let cancelled = false;
    setBigFiles(null);
    setOldFiles(null);
    const timer = window.setTimeout(() => {
      void Promise.all([
        invoke<Entry[]>("largest_files", { root: nodePath, limit: 20, includeHidden: false }),
        invoke<Entry[]>("oldest_files", { root: nodePath, limit: 20, staleDays: 365, includeHidden: false }),
      ])
        .then(([big, old]) => {
          if (cancelled) return;
          setBigFiles(big);
          setOldFiles(old);
        })
        .catch(() => {
          if (!cancelled) {
            setBigFiles([]);
            setOldFiles([]);
          }
        });
    }, 500);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [nodePath]);

  // Escape закрывает экран.
  useEffect(() => {
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

  // Корень текущей карты: глубина 1 — дети выбранного узла (обычно home).
  const shownNode = useMemo<SpaceNode | null>(() => {
    if (!report) return null;
    if (!nodePath || nodePath === report.root) return report.tree;
    return report.tree.children.find((c) => c.path === nodePath) ?? report.tree;
  }, [report, nodePath]);

  const { outer, inner } = useMemo<MapLayout>(
    () => (shownNode ? mapFor(shownNode) : { outer: [], inner: new Map() }),
    [shownNode],
  );

  const selectedRect = useMemo(() => {
    if (!selected) return null;
    const top = outer.find((r) => r.key === selected);
    if (top) return top;
    for (const kids of inner.values()) {
      const kid = kids.find((r) => r.key === selected);
      if (kid) return kid;
    }
    return null;
  }, [outer, inner, selected]);

  const clickTile = useCallback(
    (r: TreemapRect) => {
      if (r.kind === "rest") return; // остаток — не объект файловой системы
      setSelected(r.key);
      // Вход внутрь: если у узла есть разложенные дети — карта проваливается.
      if (inner.has(r.key)) setNodePath(r.key);
    },
    [inner],
  );

  const goUp = useCallback(() => {
    if (report && nodePath && nodePath !== report.root) setNodePath(report.root);
  }, [report, nodePath]);

  const trashSelected = useCallback(async () => {
    if (!selectedRect) return;
    const err = await onTrash([selectedRect.key]);
    setError(err);
    if (!err) {
      setSelected(null);
      if (nodePath) void loadReport(nodePath, true);
    }
  }, [selectedRect, onTrash, nodePath, loadReport]);

  if (!root && !error) return null;

  const usedPct = report ? diskUsedPercent(report) : 0;

  const renderTile = (
    r: TreemapRect,
    group: { x: number; y: number; w: number; h: number },
  ) => {
    const sx = group.w / MAP_W;
    const sy = group.h / MAP_H;
    const x = group.x + r.x * sx;
    const y = group.y + r.y * sy;
    const w = r.w * sx;
    const h = r.h * sy;
    const isRest = r.key === "__rest__";
    const cls =
      "tm-rect" +
      (isRest ? " tm-rest" : "") +
      (r.kind === "file" ? " tm-file" : "") +
      (selected === r.key ? " tm-sel" : "");
    const canLabel = !isRest && w >= LABEL_MIN && h >= 26;
    const short = r.label.length > 22 ? r.label.slice(0, 21) + "…" : r.label;
    return (
      <g key={`${group.x}:${group.y}:${r.key}`}>
        <rect
          className={cls}
          x={x + 1}
          y={y + 1}
          width={Math.max(0, w - 2)}
          height={Math.max(0, h - 2)}
          rx={3}
          role="button"
          tabIndex={isRest ? -1 : 0}
          aria-label={isRest ? t.spaceRest : `${short} — ${fmt(r.value)}`}
          onClick={() => clickTile(r)}
          onKeyDown={(ev) => {
            if (ev.key === "Enter" || ev.key === " ") {
              ev.preventDefault();
              clickTile(r);
            }
          }}
        >
          <title>{isRest ? t.spaceRest : `${short} — ${fmt(r.value)}`}</title>
        </rect>
        {canLabel && (
          // unslop-anything-ignore svg-text
          <text className="tm-label" x={x + 8} y={y + 18} pointerEvents="none">
            {short}
          </text>
        )}
        {canLabel && h >= 44 && (
          // unslop-anything-ignore svg-text
          <text className="tm-label tm-sub" x={x + 8} y={y + 34} pointerEvents="none">
            {fmt(r.value)}
          </text>
        )}
      </g>
    );
  };

  return (
    <div className="space-screen" role="dialog" aria-modal="true" aria-label={t.spaceScreen}>
      <div className="space-head">
        <div className="space-head-l">
          <div className="modal-title">{t.spaceScreen}</div>
          <div className="space-path">{shownNode?.path ?? root ?? ""}</div>
        </div>
        <div className="space-head-r">
          {report && (
            <div className="space-chips">
              <span className="chip">{fmt(report.total_bytes)}</span>
              <span className="chip">{report.total_files} {t.spaceFilesUnit}</span>
              {report.disk_total > 0 && (
                <span className="chip">{usedPct}% {t.spaceOfDiskShort}</span>
              )}
              {report.disk_free > 0 && (
                <span className="chip">{fmt(report.disk_free)} {t.spaceDiskFreeShort}</span>
              )}
            </div>
          )}
          <button className="act" onClick={() => void loadReport(nodePath ?? root ?? "", true)} disabled={loading}>
            {loading ? t.spaceCalculating : t.spaceRecalc}
          </button>
          <button className="act" onClick={onClose}>{t.close}</button>
        </div>
      </div>

      {loading && (
        <div className="space-progress">
          <span className="pv-dim">
            {t.spaceCalculating}
            {progress !== null ? ` · ${progress}` : ""}
          </span>
          {opIdRef.current !== null && (
            <button className="act" onClick={cancel} title={t.spaceCancelHint}>
              {t.spaceCancel}
            </button>
          )}
        </div>
      )}
      {error && <div className="conflict-warn" role="alert">{error}</div>}
      {report?.truncated && <div className="conflict-warn">{t.spaceTruncated}</div>}
      {report?.incomplete && <div className="conflict-warn">{t.spaceIncomplete}</div>}

      {shownNode && (
        <div className="space-map">
          <div className="space-crumbs">
            <button
              className={"act crumb" + (!nodePath || nodePath === report?.root ? " primary" : "")}
              onClick={() => report && setNodePath(report.root)}
            >
              {report?.tree.name || t.spaceHomeCrumb}
            </button>
            {nodePath && nodePath !== report?.root && (
              <>
                <Icon name="chevron" size={10} />
                <button className="act crumb primary" onClick={() => setNodePath(nodePath)}>
                  {nodePath.slice(nodePath.lastIndexOf("/") + 1)}
                </button>
                <button className="act" onClick={goUp} title={t.actionGoUp}>
                  <Icon name="up" size={12} />
                </button>
              </>
            )}
          </div>
          {outer.length === 0 && <p className="pv-dim">{t.spaceEmpty}</p>}
          {outer.length > 0 && (
            <svg className="treemap" viewBox={`0 0 ${MAP_W} ${MAP_H}`} preserveAspectRatio="none" aria-label={t.spaceScreen}>
              {outer.map((r) => {
                const kids = inner.get(r.key);
                if (kids) {
                  return <g key={`g:${r.key}`}>{kids.map((k) => renderTile(k, r))}</g>;
                }
                return renderTile(r, { x: 0, y: 0, w: MAP_W, h: MAP_H });
              })}
            </svg>
          )}
          <div className="space-legend">
            <span><i className="sw tm-file-sw" /> {t.spaceLegendFile}</span>
            <span><i className="sw tm-dir-sw" /> {t.spaceLegendDir}</span>
            <span><i className="sw tm-rest-sw" /> {t.spaceRest}</span>
          </div>
        </div>
      )}

      {selectedRect && selectedRect.key !== "__rest__" && (
        <div className="space-actions" role="toolbar" aria-label={t.spaceActions}>
          <span className="space-action-name" title={selectedRect.key}>
            {selectedRect.label} · {fmt(selectedRect.value)}
          </span>
          <button className="act" onClick={() => onOpenPath(selectedRect.key, selectedRect.kind !== "file")}>
            <Icon name="open" size={12} /> {t.open}
          </button>
          <button className="act" onClick={() => onReveal(selectedRect.key)}>
            <Icon name="reveal" size={12} /> {t.spaceReveal}
          </button>
          <button className="act danger" onClick={() => void trashSelected()}>
            <Icon name="trash" size={12} /> {t.trash}
          </button>
          <button className="act" onClick={() => setSelected(null)} title={t.close}>
            <Icon name="close" size={12} />
          </button>
        </div>
      )}

      <div className="space-cols">
        <div className="space-col">
          <div className="modal-title">{t.spaceBiggest}</div>
          {(bigFiles ?? []).map((e) => (
            <button key={e.path} className="space-file-row" onClick={() => onOpenPath(e.path, false)} title={e.path}>
              <span className="space-file-name"><Icon name="file" size={12} /> {e.name}</span>
              <span className="space-file-size">{fmt(e.size ?? 0)}</span>
            </button>
          ))}
          {bigFiles === null && <div className="pv-dim">{t.loading}</div>}
          {bigFiles !== null && bigFiles.length === 0 && <div className="pv-dim">{t.spaceNoContent}</div>}
        </div>
        <div className="space-col">
          <div className="modal-title">{t.spaceOldest}</div>
          {(oldFiles ?? []).map((e) => (
            <button key={e.path} className="space-file-row" onClick={() => onOpenPath(e.path, false)} title={e.path}>
              <span className="space-file-name"><Icon name="clock" size={12} /> {e.name}</span>
              <span className="space-file-size">{fmt(e.size ?? 0)}</span>
            </button>
          ))}
          {oldFiles === null && <div className="pv-dim">{t.loading}</div>}
          {oldFiles !== null && oldFiles.length === 0 && <div className="pv-dim">{t.spaceNoContent}</div>}
        </div>
      </div>
    </div>
  );
}
