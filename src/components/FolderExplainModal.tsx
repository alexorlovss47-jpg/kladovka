/**
 * «Объяснить, что здесь лежит» (0.2.6): разбивка любой папки по типам
 * файлов, топ-5 самых крупных и «мёртвые» файлы (не открывались 90+ дней).
 *
 * Только просмотр: удаления отсюда нет. Считает бэкенд (`folder_breakdown`),
 * модалка лишь переводит ключи и рисует строки. Все хуки — ВЫШЕ любых
 * ранних return (правило 0.2.4: иначе чёрное окно).
 */

import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Dict } from "../i18n";
import { fmtSizeWith } from "../format";
import { kindIcon, kindLabelKey, sharePercent, sortRowsBySize } from "../kindcats";
import { touchedText } from "../leftovers";
import type { KindBreakdown } from "../types";
import { Icon } from "./Icon";

const STALE_DAYS = 90;

type Props = {
  t: Dict;
  path: string;
  onClose: () => void;
  /** Перейти в папку найденного файла (крокнуть до родителя). */
  onGoTo?: (path: string) => void;
};

export function FolderExplainModal({ t, path, onClose, onGoTo }: Props) {
  const fmt = fmtSizeWith(t);
  const [bd, setBd] = useState<KindBreakdown | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const run = useCallback(
    async (force: boolean) => {
      setLoading(true);
      setError(null);
      try {
        const r = await invoke<KindBreakdown>("folder_breakdown", {
          path,
          staleDays: STALE_DAYS,
          force,
        });
        setBd(r);
      } catch (e) {
        setError(String(e));
      } finally {
        setLoading(false);
      }
    },
    [path],
  );

  // Расчёт при открытии. Гонки двух модалок нет — модалка одна.
  useEffect(() => {
    let cancelled = false;
    setBd(null);
    setError(null);
    invoke<KindBreakdown>("folder_breakdown", { path, staleDays: STALE_DAYS, force: false })
      .then((r) => {
        if (!cancelled) setBd(r);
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

  const rows = bd ? sortRowsBySize(bd.rows) : [];
  const now = Math.floor(Date.now() / 1000);

  return (
    // unslop-anything-ignore clickable-div
    <div className="modal-backdrop" onClick={onClose}>
      {/* unslop-anything-ignore clickable-div */}
      <div
        className="modal uninstall-modal explain-modal"
        role="dialog"
        aria-label={t.explainTitle}
        onClick={(ev) => ev.stopPropagation()}
      >
        <div className="modal-title">
          {t.explainTitle} — <span className="explain-path">{path}</span>
        </div>

        {error && <div className="conflict-warn" role="alert">{error}</div>}

        {loading && bd === null && <p className="pv-dim">{t.explainCalculating}</p>}

        {bd && bd.total_files === 0 && bd.total_bytes === 0 && (
          <p className="pv-dim">{t.explainEmpty}</p>
        )}

        {bd && bd.total_files > 0 && (
          <>
            <div className="explain-rows">
              {rows.map((r) => (
                <div className="explain-row" key={r.kind}>
                  <span className="explain-ico">
                    <Icon name={kindIcon(r.kind)} size={14} />
                  </span>
                  <span className="explain-name">{t[kindLabelKey(r.kind)]}</span>
                  <span className="explain-bar">
                    <span
                      className="explain-bar-fill"
                      style={{ width: `${sharePercent(r, bd.total_bytes)}%` }}
                    />
                  </span>
                  <span className="explain-num">
                    {sharePercent(r, bd.total_bytes)}%
                  </span>
                  <span className="explain-num">
                    {fmt(r.bytes)} · {r.files} {t.explainFiles}
                  </span>
                </div>
              ))}
            </div>

            <div className="explain-total">
              <span>{t.explainTotal}</span>
              <span>
                {fmt(bd.total_bytes)} · {bd.total_files} {t.explainFiles}
                {bd.incomplete ? ` · ${t.explainIncomplete}` : ""}
              </span>
            </div>

            <div className="modal-title" style={{ marginTop: 14 }}>
              {t.explainBigTitle}
            </div>
            {bd.big.length === 0 ? (
              <p className="pv-dim">{t.explainNoBig}</p>
            ) : (
              <div className="explain-big">
                {bd.big.map((b) => (
                  <div className="explain-big-row" key={b.path}>
                    {/* unslop-anything-ignore clickable-div */}
                    <span
                      className="explain-big-name"
                      title={b.path}
                      onClick={() => {
                        if (!onGoTo) return;
                        const dir = b.path.slice(0, b.path.lastIndexOf("/"));
                        if (dir) onGoTo(dir);
                      }}
                    >
                      {b.path.slice(b.path.lastIndexOf("/") + 1)}
                    </span>
                    <span className="explain-num">
                      {fmt(b.bytes)}
                      {b.is_old && b.modified > 0
                        ? ` · ${touchedText(t, b.modified, now)}`
                        : ""}
                    </span>
                  </div>
                ))}
              </div>
            )}

            <div className="explain-stale">
              <span className="explain-ico">
                <Icon name="clock" size={14} />
              </span>
              <span>
                {t.explainStale}:{" "}
                {bd.stale_files === 0
                  ? t.explainStaleNone
                  : t.explainStaleSummary
                      .replace("{count}", String(bd.stale_files))
                      .replace("{size}", fmt(bd.stale_bytes))
                      .replace("{days}", String(STALE_DAYS))}
              </span>
            </div>
          </>
        )}

        <div className="explain-footer">
          <div className="modal-actions">
            <button
              className="act"
              disabled={loading}
              onClick={() => void run(true)}
            >
              {loading ? t.explainCalculating : t.explainRecalc}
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
