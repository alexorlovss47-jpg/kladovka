/** Диалог подтверждения удаления программы в Корзину. */

import { invoke } from "@tauri-apps/api/core";
import type { Dict } from "../i18n";
import type { AppEntry, LeftoverEntry } from "../types";
import { LeftoversPanel } from "./LeftoversPanel";

type Props = {
  t: Dict;
  app: AppEntry;
  /** null — нет ошибки; строка — текст отказа от бэкенда. */
  error: string | null;
  busy: boolean;
  /** Программа уже в Корзине: диалог остаётся открытым ради хвостов. */
  done: boolean;
  /** Часть групповой операции не убралась: честно говорим об остатке. */
  partial: boolean;
  /** Защищённые containermanagerd-контейнеры: убрать нельзя, нужен warning. */
  protectedPaths: string[];
  /** null — скан хвостов ещё не запускался/идёт. */
  leftovers: LeftoverEntry[] | null;
  /** Выбранные хвосты: родитель держит состояние, панель только отображает. */
  checkedLeftovers: Set<string>;
  onToggleLeftover: (path: string) => void;
  onCheckAllLeftovers: () => void;
  onConfirm: () => void;
  onCancel: () => void;
  onTrashLeftovers: (paths: string[]) => void;
};

export function UninstallDialog({
  t,
  app,
  error,
  busy,
  done,
  partial,
  protectedPaths,
  leftovers,
  checkedLeftovers,
  onToggleLeftover,
  onCheckAllLeftovers,
  onConfirm,
  onCancel,
  onTrashLeftovers,
}: Props) {
  const denied = !!error && /permission|недостаточно прав/i.test(error);
  const needsAdmin = app.path.startsWith("/Applications/");
  // Контейнеры macOS удалить из приложения нельзя в принципе (EPERM даже
  // под root). Предупреждение показываем по САМОМУ факту таких путей в
  // списке, а не по наличию ошибки: после чистки программы error может быть
  // пустым, а контейнеры всё равно остались (живой случай Hush, 07.12.2026).
  const protectedLeftovers =
    (leftovers?.some((l) => l.path.includes("/Containers/")) ?? false) ||
    (error != null &&
      /permission|недостаточно прав|protected|защищен|operation not permitted/i.test(error));
  return (
    // unslop-anything-ignore clickable-div
    <div className="modal-backdrop" onClick={busy ? undefined : onCancel}>
      {/* unslop-anything-ignore clickable-div */}
      <div className="modal uninstall-modal" onClick={(ev) => ev.stopPropagation()}>
        <div className="modal-title">{t.uninstallTitle}</div>
        {done ? (
          <div className="conflict-body">
            {t.uninstallDone.replace("{name}", `«${app.name}»`)}
          </div>
        ) : (
          <div className="conflict-body">
            {t.uninstallBody.replace("{name}", `«${app.name}»`)}
          </div>
        )}
        {needsAdmin && !error && !done && (
          <div className="conflict-warn">{t.uninstallAdminHint}</div>
        )}
        {!done && !error && (
          <div className="conflict-body">{t.uninstallGroupHint}</div>
        )}
        {protectedPaths.length > 0 && (
          <div className="conflict-warn" role="alert">
            <div>
              {t.leftoversProtectedWarn.replace(
                "{count}",
                String(protectedPaths.length),
              )}
            </div>
            <div className="modal-actions" style={{ marginTop: 8 }}>
              <button
                className="act"
                disabled={busy}
                onClick={() => {
                  const path = protectedPaths[0];
                  if (path) {
                    void invoke("reveal_path", { path }).catch(() => undefined);
                  }
                }}
              >
                {t.leftoversReveal}
              </button>
              <button
                className="act danger"
                onClick={onCancel}
                disabled={busy}
                autoFocus
              >
                {t.leftoversContinueAnyway}
              </button>
            </div>
          </div>
        )}
        {partial && !error && protectedPaths.length === 0 && (
          <div className="conflict-warn">{t.uninstallPartial}</div>
        )}
        {error && (
          <div className="conflict-warn">
            {denied ? t.uninstallDeniedHint : error}
          </div>
        )}
        {!done && (
          <div className="modal-actions">
            <button className="act" onClick={onCancel} disabled={busy}>
              {t.cancel}
            </button>
            <button className="act danger" onClick={onConfirm} disabled={busy}>
              {busy ? "…" : t.uninstallConfirm}
            </button>
          </div>
        )}
        <div className="modal-title" style={{ marginTop: 16 }}>{t.leftoversTitle}</div>
        {protectedLeftovers && (
          <div className="conflict-warn">
            {t.leftoversProtected}{" "}
            <button
              className="act"
              onClick={() => {
                const path =
                  protectedPaths[0] ??
                  leftovers?.find((l) => l.path.includes("/Containers/"))?.path;
                if (path) {
                  void invoke("reveal_path", { path }).catch(() => undefined);
                }
              }}
            >
              {t.leftoversReveal}
            </button>
          </div>
        )}
        <LeftoversPanel
          t={t}
          leftovers={leftovers}
          checked={checkedLeftovers}
          onToggle={onToggleLeftover}
          onCheckAll={onCheckAllLeftovers}
          onTrash={onTrashLeftovers}
          busy={busy}
          onClose={onCancel}
          completed={done}
        />
      </div>
    </div>
  );
}
