/**
 * Карточка «След программы» (0.2.5): размер бандла, след в ~/Library
 * и список хвостов с вердиктами — только просмотр, без удаления.
 *
 * Хвосты показаны через LeftoversPanel: вердикты, иконки и относительные
 * даты уже оттуда. Но режим только для чтения: чекбоксы не рисуем,
 * кнопку «Убрать» не показываем.
 *
 * Удаление остаётся в UninstallDialog (тот же проверенный flow);
 * кнопка «В корзину» здесь лишь открывает его.
 */

import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Dict } from "../i18n";
import { fmtSizeWith } from "../format";
import type { AppEntry, AppFootprint } from "../types";
import { LeftoversPanel } from "./LeftoversPanel";

type Props = {
  t: Dict;
  app: AppEntry;
  onClose: () => void;
  /** Открыть диалог удаления (тот же flow, что и правый клик). */
  onUninstall: (app: AppEntry) => void;
  /** Сообщить родителю, что след пересчитан — обновить сайдбар-кэш. */
  onFootprint: (path: string, fp: AppFootprint) => void;
};

export function AppFootprintModal({ t, app, onClose, onUninstall, onFootprint }: Props) {
  const fmt = fmtSizeWith(t);
  const [fp, setFp] = useState<AppFootprint | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Живой расчёт при открытии. Обёрнут в useEffect; гонки двух открытых
  // карточек нет — модалка одна.
  useEffect(() => {
    let cancelled = false;
    setFp(null);
    setError(null);
    invoke<AppFootprint>("app_footprint", {
      path: app.path,
      bundleId: app.bundle_id,
      appName: app.name,
    })
      .then((r) => {
        if (cancelled) return;
        setFp(r);
        onFootprint(app.path, r);
      })
      .catch((e) => {
        if (!cancelled) setError(String(e));
      });
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [app.path]);

  const sizeText = (bytes: number | null) =>
    bytes === null ? t.footprintNotCounted : fmt(bytes);

  return (
    // unslop-anything-ignore clickable-div
    <div className="modal-backdrop" onClick={onClose}>
      {/* unslop-anything-ignore clickable-div */}
      <div className="modal uninstall-modal footprint-modal" onClick={(ev) => ev.stopPropagation()}>
        <div className="modal-title">
          {t.footprintTitle} — {app.name}
        </div>

        <div className="footprint-grid">
          <div className="footprint-row">
            <span className="footprint-label">{t.footprintBundleSize}</span>
            <span className="footprint-value">{sizeText(fp?.size_bytes ?? null)}</span>
          </div>
          <div className="footprint-row">
            <span className="footprint-label">{t.footprintLeftovers}</span>
            <span className="footprint-value">
              {fp === null
                ? t.footprintCalculating
                : fp.leftovers_count === 0
                  ? t.footprintNone
                  : t.footprintLeftoversSummary
                      .replace("{count}", String(fp.leftovers_count))
                      .replace(
                        "{size}",
                        fmt(fp.leftovers_bytes) +
                          (fp.leftovers_bytes_incomplete ? " + ?" : ""),
                      )}
            </span>
          </div>
          {fp && fp.leftovers_count > 0 && (
            <div className="footprint-row">
              <span className="footprint-label">{t.footprintTotal}</span>
              <span className="footprint-value">
                {fmt((fp.size_bytes ?? 0) + fp.leftovers_bytes)}
                {fp.size_bytes === null ? " + ?" : ""}
                {fp.leftovers_bytes_incomplete ? " + ?" : ""}
              </span>
            </div>
          )}
        </div>

        {fp?.protected && (
          <div className="conflict-warn" role="alert">
            {t.footprintProtectedWarn}
          </div>
        )}
        {error && <div className="conflict-warn">{error}</div>}

        {/* Хвосты — только просмотр: та же панель с вердиктами, но без
            чекбоксов и без кнопки удаления (readOnly). */}
        {fp !== null && fp.leftovers.length > 0 && (
          <>
            <div className="modal-title" style={{ marginTop: 16 }}>
              {t.leftoversTitle}
            </div>
            <LeftoversPanel
              t={t}
              leftovers={fp.leftovers}
              checked={new Set()}
              onToggle={() => undefined}
              onCheckAll={() => undefined}
              onTrash={() => undefined}
              busy={false}
              readOnly
            />
          </>
        )}

        <div className="footprint-footer">
          <div className="modal-actions">
            {/* «Показать в Finder» раньше жила в кнопке «⋯» сайдбара —
                переехала сюда, чтобы не потерять действие. */}
            <button
              className="act"
              onClick={() => void invoke("reveal_path", { path: app.path }).catch(() => undefined)}
            >
              {t.appsReveal}
            </button>
            <button className="act" onClick={onClose}>
              {t.close}
            </button>
            <button className="act danger" onClick={() => onUninstall(app)}>
              {t.uninstallConfirm}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
