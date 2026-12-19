/**
 * «Карта места» (0.2.7): что именно занимает место в папке.
 *
 * Дерево узлов с полосами-долями, топ самых крупных, доля от всего диска.
 * Считает бэкенд (`space_report`) с прогрессом `op-progress` и отменой
 * (`space_cancel`). Только просмотр: удаления отсюда нет.
 *
 * Все хуки — ВЫШЕ любых ранних return (правило 0.2.4).
 */

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Dict } from "../i18n";
import { fmtSizeWith } from "../format";
import { diskUsedPercent, flattenTree, topNodes, type SpaceRow } from "../space";
import type { OpProgress, SpaceNode, SpaceReport } from "../types";
import { Icon } from "./Icon";

const MAX_ROWS = 400;

type Props = {
  t: Dict;
  path: string;
  onClose: () => void;
  /** Перейти в каталог узла (клик по папке). */
  onGoTo?: (path: string) => void;
};

/** Прогресс-событие одной карты места: op_id приходит из первого события. */
type Progress = { opId: number; done: number; current: string } | null;

export function SpaceMapModal({ t, path, onClose, onGoTo }: Props) {
  const fmt = fmtSizeWith(t);
  const [report, setReport] = useState<SpaceReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [progress, setProgress] = useState<Progress>(null);
  const opIdRef = useRef<number | null>(null);

  const run = useCallback(
    async (force: boolean) => {
      setLoading(true);
      setError(null);
      setProgress(null);
      opIdRef.current = null;
      try {
        const r = await invoke<SpaceReport>("space_report", {
          path,
          depth: 2,
          force,
        });
        setReport(r);
      } catch (e) {
        const msg = String(e);
        if (msg.includes("отменено")) {
          setError(null); // отмена — не ошибка, просто остановка
        } else {
          setError(msg);
        }
      } finally {
        setLoading(false);
        setProgress(null);
      }
    },
    [path],
  );

  // Подписка на прогресс: узнаём op_id из первого события kind="space".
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
      setProgress({ opId: p.op_id, done: p.done, current: p.current });
    }).then((f) => {
      if (cancelled) f();
      else un = f;
    });
    return () => {
      cancelled = true;
      if (un) un();
    };
  }, []);

  // Расчёт при открытии.
  useEffect(() => {
    let cancelled = false;
    setReport(null);
    setError(null);
    invoke<SpaceReport>("space_report", { path, depth: 2, force: false })
      .then((r) => {
        if (!cancelled) setReport(r);
      })
      .catch((e) => {
        if (!cancelled) setError(String(e));
      });
    return () => {
      cancelled = true;
    };
  }, [path]);

  // Escape закрывает модалку.
  useEffect(() => {
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

  const rows = useMemo<SpaceRow[]>(
    () => (report ? flattenTree(report.tree, report.total_bytes).slice(0, MAX_ROWS) : []),
    [report],
  );
  const top = useMemo<SpaceNode[]>(
    () => (report ? topNodes(report.tree, 8) : []),
    [report],
  );

  const cancel = useCallback(() => {
    if (opIdRef.current !== null) {
      void invoke("space_cancel", { opId: opIdRef.current }).catch(() => undefined);
    }
  }, []);

  const usedPercent = report ? diskUsedPercent(report) : 0;

  return (
    // unslop-anything-ignore clickable-div
    <div className="modal-backdrop" onClick={onClose}>
      {/* unslop-anything-ignore clickable-div */}
      <div
        className="modal uninstall-modal space-modal"
        role="dialog"
        aria-label={t.spaceTitle}
        onClick={(ev) => ev.stopPropagation()}
      >
        <div className="modal-title">
          {t.spaceTitle} — <span className="space-path">{path}</span>
        </div>

        {error && <div className="conflict-warn" role="alert">{error}</div>}

        {loading && report === null && (
          <p className="pv-dim">
            {t.spaceCalculating}
            {progress ? ` · ${progress.done}` : ""}
          </p>
        )}

        {report && report.total_bytes === 0 && report.tree.children.length === 0 && (
          <p className="pv-dim">{t.spaceEmpty}</p>
        )}

        {report && (report.total_bytes > 0 || report.tree.children.length > 0) && (
          <>
            <div className="space-grid">
              <div className="space-row">
                <span className="space-label">{t.spaceTotal}</span>
                <span className="space-value">{fmt(report.total_bytes)}</span>
              </div>
              {report.disk_total > 0 && (
                <div className="space-row">
                  <span className="space-label">{t.spaceOfDisk}</span>
                  <span className="space-value">{usedPercent}%</span>
                </div>
              )}
              {report.disk_free > 0 && (
                <div className="space-row">
                  <span className="space-label">{t.spaceDiskFree}</span>
                  <span className="space-value">{fmt(report.disk_free)}</span>
                </div>
              )}
            </div>

            <div className="modal-title" style={{ marginTop: 14 }}>
              {t.spaceTopTitle}
            </div>
            <div className="space-top">
              {top.map((n) => (
                <div className="space-top-row" key={n.path}>
                  {/* unslop-anything-ignore clickable-div */}
                  <span
                    className="space-top-name"
                    title={n.path}
                    onClick={() => n.is_dir && onGoTo && onGoTo(n.path)}
                  >
                    <Icon name={n.is_dir ? "folder" : "file"} size={13} /> {n.name}
                  </span>
                  <span className="space-num">
                    {fmt(n.bytes)}
                    {report.total_bytes > 0
                      ? ` · ${Math.round((n.bytes / report.total_bytes) * 100)}%`
                      : ""}
                  </span>
                </div>
              ))}
            </div>

            <div className="modal-title" style={{ marginTop: 14 }}>
              {t.spaceTitle}
            </div>
            <div className="space-tree">
              {rows.map((r) => (
                <div
                  className="space-tree-row"
                  key={r.node.path}
                  style={{ paddingLeft: 6 + r.depth * 14 }}
                >
                  {/* unslop-anything-ignore clickable-div */}
                  <span
                    className="space-tree-name"
                    title={r.node.path}
                    onClick={() => r.node.is_dir && onGoTo && onGoTo(r.node.path)}
                  >
                    <Icon name={r.node.is_dir ? "folder" : "file"} size={13} /> {r.node.name}
                  </span>
                  <span className="space-bar">
                    <span
                      className="space-bar-fill"
                      style={{ width: `${Math.min(100, r.percent)}%` }}
                    />
                  </span>
                  <span className="space-num">{fmt(r.node.bytes)}</span>
                </div>
              ))}
            </div>

            {(report.truncated || report.incomplete) && (
              <div className="conflict-warn">
                {report.truncated ? t.spaceTruncated : ""}
                {report.truncated && report.incomplete ? " " : ""}
                {report.incomplete ? t.spaceIncomplete : ""}
              </div>
            )}
          </>
        )}

        <div className="space-footer">
          <div className="modal-actions">
            {loading && opIdRef.current !== null && (
              <button className="act" onClick={cancel} title={t.spaceCancelHint}>
                {t.spaceCancel}
              </button>
            )}
            <button className="act" disabled={loading} onClick={() => void run(true)}>
              {loading ? t.spaceCalculating : t.spaceRecalc}
            </button>
            <button className="act" onClick={onClose}>
              {t.close}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
